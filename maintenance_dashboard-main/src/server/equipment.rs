use std::fmt;

use serde_json::{json, Value};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use super::import::text::{clean, clean_opt, parse_frequency};
use crate::api::equipment::EquipmentInput;
use crate::api::validate::{check_code, check_name, check_optional};

#[derive(Debug)]
pub enum ServiceError {
    /// Dữ liệu người dùng nhập chưa hợp lệ.
    Invalid(String),
    /// Xung đột (trùng mã, hoặc có người khác vừa sửa).
    Conflict(String),
    NotFound,
    Db(sqlx::Error),
}

impl fmt::Display for ServiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ServiceError::Invalid(m) | ServiceError::Conflict(m) => write!(f, "{m}"),
            ServiceError::NotFound => write!(f, "Không tìm thấy thiết bị (có thể đã bị ẩn)."),
            ServiceError::Db(e) => write!(f, "Lỗi database: {e}"),
        }
    }
}

impl std::error::Error for ServiceError {}

impl From<sqlx::Error> for ServiceError {
    fn from(e: sqlx::Error) -> Self {
        ServiceError::Db(e)
    }
}

const CONFLICT_MSG: &str = "Thiết bị vừa được người khác thay đổi. Hãy tải lại trang để xem dữ liệu mới nhất rồi thử lại.";

#[derive(Clone, Debug, PartialEq)]
pub struct Normalized {
    pub code: String,
    pub name: String,
    pub group: String,
    pub location: Option<String>,
    pub model_code: Option<String>,
    pub frequency_label: String,
    pub frequency_months: i32,
}

/// "12 tháng" và "1 năm" là một: luôn lưu dạng chuẩn để dữ liệu không bị lẫn nhiều cách viết.
fn canonical_frequency(months: i32) -> String {
    if months % 12 == 0 {
        format!("{} năm", months / 12)
    } else {
        format!("{months} tháng")
    }
}

/// Chuẩn hóa và kiểm tra dữ liệu nhập. `creating = false` thì bỏ qua mã (mã không được sửa).
pub fn normalize(input: &EquipmentInput, creating: bool) -> Result<Normalized, String> {
    let code = clean(&input.code).to_uppercase();
    if creating {
        check_code(&code)?;
    }

    let name = clean(&input.name);
    check_name(&name)?;

    let group = clean(&input.group);
    if group.is_empty() {
        return Err("Hãy chọn nhóm thiết bị.".to_string());
    }

    let location = clean_opt(&input.location);
    check_optional("Vị trí", location.as_deref(), 200)?;
    let model_code = clean_opt(&input.model_code);
    check_optional("Mã thiết bị (model)", model_code.as_deref(), 100)?;

    let frequency_months = parse_frequency(&input.frequency_label).ok_or_else(|| {
        "Tần suất không hợp lệ (ví dụ: 1 tháng, 3 tháng, 6 tháng, 1 năm).".to_string()
    })?;

    Ok(Normalized {
        code,
        name,
        group,
        location,
        model_code,
        frequency_label: canonical_frequency(frequency_months),
        frequency_months,
    })
}

/// Các trường có thể sửa của một thiết bị, dùng để so sánh trước/sau và ghi nhật ký.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub name: String,
    pub group: String,
    pub location: Option<String>,
    pub model_code: Option<String>,
    pub frequency_label: String,
}

impl Snapshot {
    fn json(&self, code: &str) -> Value {
        json!({
            "code": code,
            "name": self.name,
            "group": self.group,
            "location": self.location,
            "model_code": self.model_code,
            "frequency": self.frequency_label,
        })
    }
}

/// Tên các trường (tiếng Việt) đã thay đổi giữa hai bản.
pub fn changed_fields(a: &Snapshot, b: &Snapshot) -> Vec<&'static str> {
    let mut changed = Vec::new();
    if a.name != b.name {
        changed.push("tên");
    }
    if a.group != b.group {
        changed.push("nhóm");
    }
    if a.location != b.location {
        changed.push("vị trí");
    }
    if a.model_code != b.model_code {
        changed.push("mã thiết bị");
    }
    if a.frequency_label != b.frequency_label {
        changed.push("tần suất");
    }
    changed
}

async fn log_history(
    conn: &mut PgConnection,
    actor: Uuid,
    entity_id: Uuid,
    action: &str,
    summary: &str,
    before: Option<Value>,
    after: Option<Value>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO maintenance_history \
             (user_id, entity_type, entity_id, action, summary, before_data, after_data) \
         VALUES ($1, 'equipment', $2, $3, $4, $5, $6)",
    )
    .bind(actor)
    .bind(entity_id)
    .bind(action)
    .bind(summary)
    .bind(before)
    .bind(after)
    .execute(conn)
    .await?;
    Ok(())
}

async fn group_id(conn: &mut PgConnection, name: &str) -> Result<Uuid, ServiceError> {
    let id: Option<Uuid> = sqlx::query_scalar("SELECT id FROM equipment_groups WHERE name = $1")
        .bind(name)
        .fetch_optional(conn)
        .await?;
    id.ok_or_else(|| ServiceError::Invalid("Nhóm thiết bị không tồn tại.".to_string()))
}

/// Đọc thiết bị và KHÓA dòng đó đến hết transaction, rồi kiểm tra phiên bản.
async fn load_for_update(
    conn: &mut PgConnection,
    id: Uuid,
    version: i64,
) -> Result<(Snapshot, String), ServiceError> {
    type Row = (String, String, Option<String>, Option<String>, String, String, i64);
    let row: Option<Row> = sqlx::query_as(
        "SELECT e.name, g.name, e.location, e.model_code, e.frequency_label, e.code, \
                (extract(epoch from e.updated_at) * 1000000)::bigint \
         FROM equipment e JOIN equipment_groups g ON g.id = e.group_id \
         WHERE e.id = $1 AND e.deleted_at IS NULL \
         FOR UPDATE OF e",
    )
    .bind(id)
    .fetch_optional(conn)
    .await?;

    let Some((name, group, location, model_code, frequency_label, code, current)) = row else {
        return Err(ServiceError::NotFound);
    };
    if current != version {
        return Err(ServiceError::Conflict(CONFLICT_MSG.to_string()));
    }
    Ok((
        Snapshot { name, group, location, model_code, frequency_label },
        code,
    ))
}

/// Thêm thiết bị mới. Trả về mã thiết bị đã chuẩn hóa.
pub async fn create(pool: &PgPool, actor: Uuid, input: &EquipmentInput) -> Result<String, ServiceError> {
    let n = normalize(input, true).map_err(ServiceError::Invalid)?;
    let mut tx = pool.begin().await?;

    let gid = group_id(&mut tx, &n.group).await?;

    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM equipment WHERE upper(code) = upper($1) AND deleted_at IS NULL)",
    )
    .bind(&n.code)
    .fetch_one(&mut *tx)
    .await?;
    let duplicate = || ServiceError::Conflict(format!("Mã thiết bị {} đã tồn tại.", n.code));
    if exists {
        return Err(duplicate());
    }

    let inserted = sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO equipment (code, name, group_id, location, model_code, frequency_label, frequency_months) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
    )
    .bind(&n.code)
    .bind(&n.name)
    .bind(gid)
    .bind(&n.location)
    .bind(&n.model_code)
    .bind(&n.frequency_label)
    .bind(n.frequency_months)
    .fetch_one(&mut *tx)
    .await;
    let id = match inserted {
        Ok(id) => id,
        // Hai người thêm cùng một mã gần như cùng lúc: chỉ mục duy nhất của database chặn người đến sau
        Err(sqlx::Error::Database(db)) if db.is_unique_violation() => return Err(duplicate()),
        Err(e) => return Err(e.into()),
    };

    let after = Snapshot {
        name: n.name.clone(),
        group: n.group.clone(),
        location: n.location.clone(),
        model_code: n.model_code.clone(),
        frequency_label: n.frequency_label.clone(),
    };
    log_history(
        &mut tx,
        actor,
        id,
        "CREATE",
        &format!("Thêm thiết bị {} ({})", n.code, n.name),
        None,
        Some(after.json(&n.code)),
    )
    .await?;

    tx.commit().await?;
    Ok(n.code)
}

/// Sửa thiết bị. `version` là phiên bản bản ghi lúc người dùng mở form.
pub async fn update(
    pool: &PgPool,
    actor: Uuid,
    id: Uuid,
    version: i64,
    input: &EquipmentInput,
) -> Result<String, ServiceError> {
    let n = normalize(input, false).map_err(ServiceError::Invalid)?;
    let mut tx = pool.begin().await?;

    let (before, code) = load_for_update(&mut tx, id, version).await?;
    let after = Snapshot {
        name: n.name.clone(),
        group: n.group.clone(),
        location: n.location.clone(),
        model_code: n.model_code.clone(),
        frequency_label: n.frequency_label.clone(),
    };
    let changed = changed_fields(&before, &after);
    if changed.is_empty() {
        return Err(ServiceError::Invalid("Không có thay đổi nào để lưu.".to_string()));
    }

    let gid = group_id(&mut tx, &n.group).await?;
    sqlx::query(
        "UPDATE equipment \
         SET name = $2, group_id = $3, location = $4, model_code = $5, \
             frequency_label = $6, frequency_months = $7 \
         WHERE id = $1",
    )
    .bind(id)
    .bind(&n.name)
    .bind(gid)
    .bind(&n.location)
    .bind(&n.model_code)
    .bind(&n.frequency_label)
    .bind(n.frequency_months)
    .execute(&mut *tx)
    .await?;

    log_history(
        &mut tx,
        actor,
        id,
        "UPDATE",
        &format!("Sửa thiết bị {code}: {}", changed.join(", ")),
        Some(before.json(&code)),
        Some(after.json(&code)),
    )
    .await?;

    tx.commit().await?;
    Ok(code)
}

/// Ẩn thiết bị (không xóa): kế hoạch, lịch và lịch sử vẫn được giữ.
pub async fn hide(pool: &PgPool, actor: Uuid, id: Uuid, version: i64) -> Result<String, ServiceError> {
    let mut tx = pool.begin().await?;

    let (before, code) = load_for_update(&mut tx, id, version).await?;
    sqlx::query("UPDATE equipment SET deleted_at = now() WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;

    log_history(
        &mut tx,
        actor,
        id,
        "DELETE",
        &format!("Ẩn thiết bị {code} ({})", before.name),
        Some(before.json(&code)),
        None,
    )
    .await?;

    tx.commit().await?;
    Ok(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(code: &str, name: &str, group: &str, freq: &str) -> EquipmentInput {
        EquipmentInput {
            code: code.to_string(),
            name: name.to_string(),
            group: group.to_string(),
            location: "  ".to_string(),
            model_code: String::new(),
            frequency_label: freq.to_string(),
        }
    }

    #[test]
    fn normalizes_and_canonicalizes() {
        let n = normalize(&input(" tb-01 ", "  Bơm   nước ", "NƯỚC", "6  Tháng"), true).unwrap();
        assert_eq!(n.code, "TB-01");
        assert_eq!(n.name, "Bơm nước");
        assert_eq!(n.location, None);
        assert_eq!(n.frequency_label, "6 tháng");
        assert_eq!(n.frequency_months, 6);

        // "12 tháng" và "1 năm" cùng một dạng chuẩn
        assert_eq!(normalize(&input("A1", "x", "g", "12 tháng"), true).unwrap().frequency_label, "1 năm");
    }

    #[test]
    fn rejects_bad_input() {
        assert!(normalize(&input("a b", "x", "g", "6 tháng"), true).is_err()); // mã sai
        assert!(normalize(&input("A1", "  ", "g", "6 tháng"), true).is_err()); // tên trống
        assert!(normalize(&input("A1", "x", " ", "6 tháng"), true).is_err()); // chưa chọn nhóm
        assert!(normalize(&input("A1", "x", "g", "7 ngày"), true).is_err()); // tần suất lạ
        // Khi sửa, mã không được kiểm tra (mã không đổi)
        assert!(normalize(&input("", "x", "g", "3 tháng"), false).is_ok());
    }

    #[test]
    fn lists_changed_fields() {
        let a = Snapshot {
            name: "A".into(),
            group: "G".into(),
            location: None,
            model_code: None,
            frequency_label: "6 tháng".into(),
        };
        assert!(changed_fields(&a, &a.clone()).is_empty());

        let mut b = a.clone();
        b.name = "B".into();
        b.location = Some("Tầng 2".into());
        assert_eq!(changed_fields(&a, &b), vec!["tên", "vị trí"]);
    }
}