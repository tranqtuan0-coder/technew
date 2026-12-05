use serde_json::{json, Value};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use super::password::{generate_temp_password, hash_password};
use super::users::{Role, UserError};
use crate::api::settings::role_label;
use crate::api::validate::check_full_name;
use super::throttle::WINDOW_MINUTES;
/// Thao tác của Admin lên một tài khoản.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    SetRole(Role),
    SetActive(bool),
    ResetPassword,
}

#[derive(Clone, Debug)]
pub struct Target {
    pub id: Uuid,
    pub role: Role,
    pub active: bool,
}

/// Quy tắc an toàn. `other_active_admins` = số Admin đang hoạt động KHÔNG kể tài khoản bị tác động.
///
/// - Không tự khóa, tự hạ quyền hoặc tự đặt lại mật khẩu của chính mình.
/// - Luôn còn ít nhất một Admin đang hoạt động.
pub fn check_rules(actor: Uuid, target: &Target, change: &Change, other_active_admins: usize) -> Result<(), String> {
    let is_self = actor == target.id;
    let is_last_admin = target.role == Role::Admin && target.active && other_active_admins == 0;
    let last_admin_msg = "Phải còn ít nhất một quản trị viên đang hoạt động.";

    match change {
        Change::ResetPassword => {
            if is_self {
                return Err(
                    "Hãy dùng chức năng Đổi mật khẩu của chính bạn thay vì đặt lại.".to_string()
                );
            }
            Ok(())
        }
        Change::SetActive(false) => {
            if is_self {
                return Err("Bạn không thể tự khóa tài khoản của chính mình.".to_string());
            }
            if is_last_admin {
                return Err(last_admin_msg.to_string());
            }
            Ok(())
        }
        Change::SetActive(true) => Ok(()),
        Change::SetRole(role) => {
            if *role != Role::Admin {
                if is_self {
                    return Err("Bạn không thể tự hạ quyền của chính mình.".to_string());
                }
                if is_last_admin {
                    return Err(last_admin_msg.to_string());
                }
            }
            Ok(())
        }
    }
}

/// Tài khoản bị tác động, đã khóa hàng trong transaction.
struct Locked {
    target: Target,
    username: String,
    full_name: String,
    other_active_admins: usize,
}

/// Khóa hàng các Admin đang hoạt động (theo thứ tự cố định để không bị kẹt khóa lẫn nhau), rồi khóa và đọc tài khoản đích.
/// Nhờ đó hai Admin cùng lúc hạ quyền lẫn nhau cũng không thể làm hệ thống mất hết Admin.
async fn lock_and_load(conn: &mut PgConnection, target_id: Uuid) -> Result<Locked, UserError> {
    let admins: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM users WHERE role = 'ADMIN' AND is_active ORDER BY id FOR UPDATE")
            .fetch_all(&mut *conn)
            .await?;

    let row: Option<(Uuid, String, String, String, bool)> = sqlx::query_as(
        "SELECT id, username, full_name, role, is_active FROM users WHERE id = $1 FOR UPDATE",
    )
    .bind(target_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((id, username, full_name, role, active)) = row else {
        return Err(UserError::Invalid("Không tìm thấy tài khoản.".to_string()));
    };
    let role = Role::parse(&role)
        .ok_or_else(|| UserError::Invalid("Vai trò của tài khoản không hợp lệ.".to_string()))?;

    Ok(Locked {
        other_active_admins: admins.iter().filter(|a| **a != id).count(),
        target: Target { id, role, active },
        username,
        full_name,
    })
}

async fn log_user_event(
    conn: &mut PgConnection,
    actor: Uuid,
    target_id: Uuid,
    action: &str,
    summary: &str,
    before: Value,
    after: Value,
) -> Result<(), sqlx::Error> {
    // Nhật ký chỉ ghi sự kiện, tuyệt đối không ghi mật khẩu hay mã băm
    sqlx::query(
        "INSERT INTO maintenance_history (user_id, entity_type, entity_id, action, summary, before_data, after_data) \
         VALUES ($1, 'user', $2, $3, $4, $5, $6)",
    )
    .bind(actor)
    .bind(target_id)
    .bind(action)
    .bind(summary)
    .bind(Some(before))
    .bind(Some(after))
    .execute(conn)
    .await?;
    Ok(())
}

fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Sửa họ tên và vai trò. Đổi vai trò thì đăng xuất mọi thiết bị của người đó. Trả về tên đăng nhập.
pub async fn update(
    pool: &PgPool,
    actor: Uuid,
    target_id: Uuid,
    full_name: &str,
    role_text: &str,
) -> Result<String, UserError> {
    let role = Role::parse(role_text).ok_or_else(|| UserError::Invalid("Vai trò không hợp lệ.".to_string()))?;
    let full_name = collapse(full_name);
    check_full_name(&full_name).map_err(UserError::Invalid)?;

    let mut tx = pool.begin().await?;
    let locked = lock_and_load(&mut tx, target_id).await?;

    let role_changed = locked.target.role != role;
    let name_changed = locked.full_name != full_name;
    if !role_changed && !name_changed {
        return Err(UserError::Invalid("Không có thay đổi nào để lưu.".to_string()));
    }
    if role_changed {
        check_rules(actor, &locked.target, &Change::SetRole(role), locked.other_active_admins)
            .map_err(UserError::Invalid)?;
    }

    sqlx::query("UPDATE users SET full_name = $2, role = $3 WHERE id = $1")
        .bind(target_id)
        .bind(&full_name)
        .bind(role.as_str())
        .execute(&mut *tx)
        .await?;
    if role_changed {
        sqlx::query("DELETE FROM sessions WHERE user_id = $1")
            .bind(target_id)
            .execute(&mut *tx)
            .await?;
    }

    let mut parts = Vec::new();
    if name_changed {
        parts.push("đổi họ tên".to_string());
    }
    if role_changed {
        parts.push(format!(
            "đổi vai trò {} → {}",
            role_label(locked.target.role.as_str()),
            role_label(role.as_str())
        ));
    }
    log_user_event(
        &mut tx,
        actor,
        target_id,
        "UPDATE",
        &format!("Sửa tài khoản {}: {}", locked.username, parts.join("; ")),
        json!({ "username": locked.username, "full_name": locked.full_name, "role": locked.target.role.as_str() }),
        json!({ "username": locked.username, "full_name": full_name, "role": role.as_str() }),
    )
    .await?;

    tx.commit().await?;
    Ok(locked.username)
}

/// Khóa hoặc mở khóa. Khóa thì đăng xuất mọi thiết bị của người đó. Trả về tên đăng nhập.
pub async fn set_active(pool: &PgPool, actor: Uuid, target_id: Uuid, active: bool) -> Result<String, UserError> {
    let mut tx = pool.begin().await?;
    let locked = lock_and_load(&mut tx, target_id).await?;

    if locked.target.active == active {
        return Err(UserError::Invalid("Tài khoản đã ở trạng thái này.".to_string()));
    }
    check_rules(actor, &locked.target, &Change::SetActive(active), locked.other_active_admins)
        .map_err(UserError::Invalid)?;

    sqlx::query("UPDATE users SET is_active = $2 WHERE id = $1")
        .bind(target_id)
        .bind(active)
        .execute(&mut *tx)
        .await?;
    if !active {
        sqlx::query("DELETE FROM sessions WHERE user_id = $1")
            .bind(target_id)
            .execute(&mut *tx)
            .await?;
    }

    let summary = if active {
        format!("Mở khóa tài khoản {}", locked.username)
    } else {
        format!("Khóa tài khoản {}", locked.username)
    };
    log_user_event(
        &mut tx,
        actor,
        target_id,
        "UPDATE",
        &summary,
        json!({ "username": locked.username, "is_active": locked.target.active }),
        json!({ "username": locked.username, "is_active": active }),
    )
    .await?;

    tx.commit().await?;
    Ok(locked.username)
}

/// Đặt lại mật khẩu của người khác. Trả về (tên đăng nhập, mật khẩu tạm). Mật khẩu tạm không được lưu ở đâu cả.
pub async fn reset_password(pool: &PgPool, actor: Uuid, target_id: Uuid) -> Result<(String, String), UserError> {
    // Băm mật khẩu trước khi mở transaction: Argon2 cố ý chạy chậm
    let temp = generate_temp_password();
    let hash = hash_password(&temp).map_err(UserError::Invalid)?;

    let mut tx = pool.begin().await?;
    let locked = lock_and_load(&mut tx, target_id).await?;

    check_rules(actor, &locked.target, &Change::ResetPassword, locked.other_active_admins)
        .map_err(UserError::Invalid)?;
    if !locked.target.active {
        return Err(UserError::Invalid(
            "Hãy mở khóa tài khoản trước khi đặt lại mật khẩu.".to_string(),
        ));
    }

    sqlx::query("UPDATE users SET password_hash = $2, must_change_password = TRUE WHERE id = $1")
        .bind(target_id)
        .bind(&hash)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM sessions WHERE user_id = $1")
        .bind(target_id)
        .execute(&mut *tx)
        .await?;

    log_user_event(
        &mut tx,
        actor,
        target_id,
        "UPDATE",
        &format!("Quản trị viên đặt lại mật khẩu của {}", locked.username),
        json!({ "username": locked.username }),
        json!({ "username": locked.username, "must_change_password": true }),
    )
    .await?;

    tx.commit().await?;
    Ok((locked.username, temp))
}
/// Mở khóa đăng nhập tạm thời (xóa các lần sai gần đây của tài khoản). Trả về tên đăng nhập.
pub async fn unlock_login(pool: &PgPool, actor: Uuid, target_id: Uuid) -> Result<String, UserError> {
    let mut tx = pool.begin().await?;
    let username: Option<String> = sqlx::query_scalar("SELECT username FROM users WHERE id = $1")
        .bind(target_id)
        .fetch_optional(&mut *tx)
        .await?;
    let Some(username) = username else {
        return Err(UserError::Invalid("Không tìm thấy tài khoản.".to_string()));
    };

    let cleared = sqlx::query(
        "DELETE FROM login_attempts \
         WHERE username = $1 AND NOT success AND created_at > now() - make_interval(mins => $2)",
    )
    .bind(&username)
    .bind(WINDOW_MINUTES as i32)
    .execute(&mut *tx)
    .await?
    .rows_affected();

    log_user_event(
        &mut tx,
        actor,
        target_id,
        "UPDATE",
        &format!("Mở khóa đăng nhập cho {username}"),
        json!({ "username": username, "failed_attempts": cleared }),
        json!({ "username": username, "failed_attempts": 0 }),
    )
    .await?;

    tx.commit().await?;
    Ok(username)
}
#[cfg(test)]
mod tests {
    use super::*;

    const ME: &str = "11111111-1111-1111-1111-111111111111";
    const OTHER: &str = "22222222-2222-2222-2222-222222222222";

    fn id(text: &str) -> Uuid {
        text.parse().unwrap()
    }

    fn target(text: &str, role: Role, active: bool) -> Target {
        Target { id: id(text), role, active }
    }

    #[test]
    fn cannot_lock_demote_or_reset_yourself() {
        let me = target(ME, Role::Admin, true);
        assert!(check_rules(id(ME), &me, &Change::SetActive(false), 3).is_err());
        assert!(check_rules(id(ME), &me, &Change::SetRole(Role::Editor), 3).is_err());
        assert!(check_rules(id(ME), &me, &Change::SetRole(Role::Viewer), 3).is_err());
        assert!(check_rules(id(ME), &me, &Change::ResetPassword, 3).is_err());
        // Giữ nguyên vai trò Admin cho chính mình thì được (ví dụ chỉ đổi họ tên)
        assert!(check_rules(id(ME), &me, &Change::SetRole(Role::Admin), 3).is_ok());
    }

    #[test]
    fn can_manage_other_people() {
        let other = target(OTHER, Role::Editor, true);
        assert!(check_rules(id(ME), &other, &Change::SetActive(false), 1).is_ok());
        assert!(check_rules(id(ME), &other, &Change::SetRole(Role::Admin), 1).is_ok());
        assert!(check_rules(id(ME), &other, &Change::ResetPassword, 1).is_ok());
        let locked = target(OTHER, Role::Viewer, false);
        assert!(check_rules(id(ME), &locked, &Change::SetActive(true), 1).is_ok());
    }

    #[test]
    fn last_active_admin_is_protected() {
        // Trường hợp hai Admin cùng lúc tác động lẫn nhau: người cuối cùng không bị khóa hay hạ quyền
        let last = target(OTHER, Role::Admin, true);
        assert!(check_rules(id(ME), &last, &Change::SetActive(false), 0).is_err());
        assert!(check_rules(id(ME), &last, &Change::SetRole(Role::Viewer), 0).is_err());
        // Còn Admin khác thì được
        assert!(check_rules(id(ME), &last, &Change::SetActive(false), 1).is_ok());
        assert!(check_rules(id(ME), &last, &Change::SetRole(Role::Editor), 1).is_ok());
        // Admin đã bị khóa thì không còn tính là Admin hoạt động
        let inactive_admin = target(OTHER, Role::Admin, false);
        assert!(check_rules(id(ME), &inactive_admin, &Change::SetRole(Role::Viewer), 0).is_ok());
    }

    #[test]
    fn username_rule_matches_the_server_rule() {
        use crate::api::validate::check_username;
        use crate::server::auth::users::validate_username;
        for sample in ["nguyenvana", "an.tran-02", "Admin", "ab", "nguyễnvăn", "a b c", "ok_user", "x".repeat(33).as_str()] {
            assert_eq!(
                check_username(sample).is_ok(),
                validate_username(sample).is_ok(),
                "hai quy tắc lệch nhau ở \"{sample}\""
            );
        }
    }

    #[test]
    fn names_are_collapsed() {
        assert_eq!(collapse("  Nguyễn   Văn  An "), "Nguyễn Văn An");
    }
}