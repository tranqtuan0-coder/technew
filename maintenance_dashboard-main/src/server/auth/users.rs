use std::fmt;

use serde_json::json;
use sqlx::types::Uuid;
use sqlx::PgPool;

use super::password::{dummy_verify, generate_temp_password, hash_password, verify_password};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Admin,
    Editor,
    Viewer,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Admin => "ADMIN",
            Role::Editor => "EDITOR",
            Role::Viewer => "VIEWER",
        }
    }

    pub fn parse(s: &str) -> Option<Role> {
        match s.trim().to_uppercase().as_str() {
            "ADMIN" => Some(Role::Admin),
            "EDITOR" => Some(Role::Editor),
            "VIEWER" => Some(Role::Viewer),
            _ => None,
        }
    }

    /// Được sửa lịch bảo trì và thiết bị?
    pub fn can_edit(self) -> bool {
        matches!(self, Role::Admin | Role::Editor)
    }

    /// Được quản lý người dùng và nhập/xuất dữ liệu?
    pub fn is_admin(self) -> bool {
        self == Role::Admin
    }
}

#[derive(Clone, Debug)]
pub struct AuthUser {
    pub id: Uuid,
    pub username: String,
    pub full_name: String,
    pub role: Role,
    pub must_change_password: bool,
}

#[derive(Debug)]
pub enum UserError {
    Invalid(String),
    AlreadyExists(String),
    Db(sqlx::Error),
}

impl fmt::Display for UserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UserError::Invalid(msg) => write!(f, "{msg}"),
            UserError::AlreadyExists(u) => write!(f, "Tên đăng nhập \"{u}\" đã tồn tại"),
            UserError::Db(e) => write!(f, "Lỗi database: {e}"),
        }
    }
}

impl std::error::Error for UserError {}

impl From<sqlx::Error> for UserError {
    fn from(e: sqlx::Error) -> Self {
        UserError::Db(e)
    }
}

/// Khớp đúng ràng buộc của database: chữ thường, số, dấu chấm, gạch dưới, gạch ngang; 3 đến 32 ký tự.
pub fn validate_username(username: &str) -> Result<(), String> {
    let len = username.chars().count();
    let ok_chars = username
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-'));
    if (3..=32).contains(&len) && ok_chars {
        Ok(())
    } else {
        Err(format!(
            "Tên đăng nhập \"{username}\" không hợp lệ: chỉ dùng chữ thường không dấu, số, dấu chấm, gạch dưới, gạch ngang (3 đến 32 ký tự)"
        ))
    }
}

type UserRow = (Uuid, String, String, String, bool);

fn to_auth_user(row: UserRow) -> Option<AuthUser> {
    let (id, username, full_name, role, must_change_password) = row;
    Some(AuthUser {
        id,
        username,
        full_name,
        role: Role::parse(&role)?,
        must_change_password,
    })
}

pub(crate) fn user_from_row(row: UserRow) -> Option<AuthUser> {
    to_auth_user(row)
}

/// Tạo tài khoản. Trả về MẬT KHẨU TẠM (chỉ có thể xem một lần, database không lưu bản gốc).
pub async fn create_user(
    pool: &PgPool,
    actor: Option<Uuid>,
    username: &str,
    full_name: &str,
    role: Role,
) -> Result<String, UserError> {
    let username = username.trim().to_lowercase();
    validate_username(&username).map_err(UserError::Invalid)?;
    let full_name = full_name.split_whitespace().collect::<Vec<_>>().join(" ");
    if full_name.is_empty() {
        return Err(UserError::Invalid("Họ tên không được để trống".to_string()));
    }

    let temp_password = generate_temp_password();
    let hash = hash_password(&temp_password).map_err(UserError::Invalid)?;

    let mut tx = pool.begin().await?;
    let inserted = sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO users (username, full_name, password_hash, role, must_change_password) \
         VALUES ($1, $2, $3, $4, TRUE) RETURNING id",
    )
    .bind(&username)
    .bind(&full_name)
    .bind(&hash)
    .bind(role.as_str())
    .fetch_one(&mut *tx)
    .await;

    let user_id = match inserted {
        Ok(id) => id,
        Err(sqlx::Error::Database(db)) if db.is_unique_violation() => {
            return Err(UserError::AlreadyExists(username));
        }
        Err(e) => return Err(e.into()),
    };

    sqlx::query(
        "INSERT INTO maintenance_history (user_id, entity_type, entity_id, action, summary, after_data) \
         VALUES ($1, 'user', $2, 'CREATE', $3, $4)",
    )
    .bind(actor)
    .bind(user_id)
    .bind(format!("Tạo tài khoản {username} (vai trò {})", role.as_str()))
    .bind(json!({ "username": username, "full_name": full_name, "role": role.as_str() }))
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(temp_password)
}

pub async fn find_user_id(pool: &PgPool, username: &str) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar("SELECT id FROM users WHERE username = $1")
        .bind(username.trim().to_lowercase())
        .fetch_optional(pool)
        .await
}

/// Đặt mật khẩu mới. Luôn đăng xuất mọi thiết bị của người đó.
/// `must_change = true` khi quản trị viên đặt lại (người dùng phải tự đổi ở lần đăng nhập kế tiếp).
pub async fn set_password(
    pool: &PgPool,
    actor: Option<Uuid>,
    user_id: Uuid,
    new_password: &str,
    must_change: bool,
    summary: &str,
) -> Result<(), UserError> {
    let hash = hash_password(new_password).map_err(UserError::Invalid)?;

    let mut tx = pool.begin().await?;
    let updated = sqlx::query(
        "UPDATE users SET password_hash = $2, must_change_password = $3 WHERE id = $1",
    )
    .bind(user_id)
    .bind(&hash)
    .bind(must_change)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if updated == 0 {
        return Err(UserError::Invalid("Không tìm thấy người dùng".to_string()));
    }

    sqlx::query("DELETE FROM sessions WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;

    // Lịch sử chỉ ghi sự kiện, tuyệt đối không ghi mật khẩu
    sqlx::query(
        "INSERT INTO maintenance_history (user_id, entity_type, entity_id, action, summary) \
         VALUES ($1, 'user', $2, 'UPDATE', $3)",
    )
    .bind(actor)
    .bind(user_id)
    .bind(summary)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(())
}

/// Kiểm tra tên đăng nhập và mật khẩu. Sai tên hay sai mật khẩu đều trả `None`, không phân biệt.
pub async fn authenticate(
    pool: &PgPool,
    username: &str,
    password: &str,
) -> Result<Option<AuthUser>, sqlx::Error> {
    let row: Option<(Uuid, String, String, String, bool, String)> = sqlx::query_as(
        "SELECT id, username, full_name, role, must_change_password, password_hash \
         FROM users WHERE username = $1 AND is_active",
    )
    .bind(username.trim().to_lowercase())
    .fetch_optional(pool)
    .await?;

    match row {
        Some((id, uname, full_name, role, must_change, hash)) => {
            if !verify_password(password, &hash) {
                return Ok(None);
            }
            Ok(to_auth_user((id, uname, full_name, role, must_change)))
        }
        None => {
            dummy_verify(password);
            Ok(None)
        }
    }
}

/// Tạo tài khoản ADMIN đầu tiên từ biến môi trường khi database chưa có người dùng.
/// Chỉ chạy khi bảng users rỗng; không ghi đè tài khoản đã tồn tại.
pub async fn seed_admin(pool: &PgPool) -> Result<(), String> {
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?;
    if count > 0 {
        return Ok(());
    }
    let username = std::env::var("ADMIN_USERNAME")
        .map_err(|_| "Database chưa có tài khoản. Cần cấu hình ADMIN_USERNAME.".to_string())?
        .trim()
        .to_lowercase();
    let password = std::env::var("ADMIN_PASSWORD")
        .map_err(|_| "Database chưa có tài khoản. Cần cấu hình ADMIN_PASSWORD.".to_string())?;
    validate_username(&username)?;
    super::password::validate_new_password(&password, &username)?;
    let hash = hash_password(&password)?;
    sqlx::query(
        "INSERT INTO users (username, full_name, password_hash, role, must_change_password, is_active) \
         VALUES ($1, 'Quản trị hệ thống', $2, 'ADMIN', FALSE, TRUE) \
         ON CONFLICT (username) DO NOTHING",
    )
    .bind(&username)
    .bind(hash)
    .execute(pool)
    .await
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub struct UserSummary {
    pub username: String,
    pub full_name: String,
    pub role: String,
    pub must_change_password: bool,
    pub is_active: bool,
}

pub async fn list_users(pool: &PgPool) -> Result<Vec<UserSummary>, sqlx::Error> {
    let rows: Vec<(String, String, String, bool, bool)> = sqlx::query_as(
        "SELECT username, full_name, role, must_change_password, is_active FROM users ORDER BY username",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(username, full_name, role, must_change_password, is_active)| UserSummary {
            username,
            full_name,
            role,
            must_change_password,
            is_active,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usernames_follow_database_rule() {
        assert!(validate_username("nguyenvana").is_ok());
        assert!(validate_username("an.tran-02").is_ok());
        assert!(validate_username("Admin").is_err()); // viết hoa
        assert!(validate_username("ab").is_err()); // quá ngắn
        assert!(validate_username("nguyễnvăn").is_err()); // có dấu
        assert!(validate_username("a b c").is_err()); // có khoảng trắng
    }

    #[test]
    fn roles_parse_and_permissions() {
        assert_eq!(Role::parse(" editor "), Some(Role::Editor));
        assert_eq!(Role::parse("khác"), None);
        assert!(Role::Admin.can_edit() && Role::Admin.is_admin());
        assert!(Role::Editor.can_edit() && !Role::Editor.is_admin());
        assert!(!Role::Viewer.can_edit() && !Role::Viewer.is_admin());
    }
}