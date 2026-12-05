use std::collections::{HashMap, HashSet};

use serde_json::json;
use sqlx::types::Uuid;
use sqlx::PgPool;

use super::equipment::ServiceError;
use crate::api::annual::{diff_months, month_list, CopyPreview, PlanChange};

const MAX_DEVICES_PER_SAVE: usize = 500;

#[derive(Debug)]
pub struct SaveOutcome {
    pub devices: usize,
    pub added: usize,
    pub removed: usize,
}

/// Thay đổi đã được kiểm tra và chuẩn hóa.
#[derive(Debug, PartialEq)]
pub struct Validated {
    pub id: Uuid,
    pub version: i64,
    pub months: Vec<i16>,
}

pub fn validate_changes(year: i32, changes: &[PlanChange]) -> Result<Vec<Validated>, String> {
    if !(2000..=2100).contains(&year) {
        return Err("Năm không hợp lệ.".to_string());
    }
    if changes.is_empty() {
        return Err("Không có thay đổi nào để lưu.".to_string());
    }
    if changes.len() > MAX_DEVICES_PER_SAVE {
        return Err(format!("Mỗi lần chỉ lưu tối đa {MAX_DEVICES_PER_SAVE} thiết bị."));
    }

    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(changes.len());
    for c in changes {
        let id = c
            .equipment_id
            .parse::<Uuid>()
            .map_err(|_| "Mã nội bộ của thiết bị không hợp lệ.".to_string())?;
        if !seen.insert(id) {
            return Err("Một thiết bị xuất hiện hai lần trong yêu cầu.".to_string());
        }
        if c.months.iter().any(|m| !(1..=12).contains(m)) {
            return Err("Tháng phải nằm trong khoảng từ 1 đến 12.".to_string());
        }
        let mut months = c.months.clone();
        months.sort_unstable();
        months.dedup();
        out.push(Validated { id, version: c.plan_version, months });
    }
    Ok(out)
}

fn conflict_codes(mut codes: Vec<String>) -> String {
    codes.sort();
    let total = codes.len();
    let shown: Vec<String> = codes.into_iter().take(5).collect();
    let more = if total > 5 { format!(" và {} thiết bị khác", total - 5) } else { String::new() };
    format!("{}{more}", shown.join(", "))
}

/// Lưu các thay đổi kế hoạch năm trong MỘT transaction.
pub async fn save(
    pool: &PgPool,
    actor: Uuid,
    year: i32,
    changes: &[PlanChange],
) -> Result<SaveOutcome, ServiceError> {
    let items = validate_changes(year, changes).map_err(ServiceError::Invalid)?;
    let ids: Vec<Uuid> = items.iter().map(|i| i.id).collect();
    let mut tx = pool.begin().await?;

    // 1. Thiết bị phải còn tồn tại (chưa bị ẩn)
    let code_rows: Vec<(Uuid, String)> =
        sqlx::query_as("SELECT id, code FROM equipment WHERE id = ANY($1) AND deleted_at IS NULL")
            .bind(&ids)
            .fetch_all(&mut *tx)
            .await?;
    let codes: HashMap<Uuid, String> = code_rows.into_iter().collect();
    if codes.len() != ids.len() {
        return Err(ServiceError::Conflict(
            "Có thiết bị không còn tồn tại hoặc đã bị ẩn. Hãy hủy thay đổi và tải lại trang.".to_string(),
        ));
    }

    // 2. Khóa các kế hoạch hiện có của năm này đến hết transaction
    let existing: Vec<(Uuid, Uuid, i64)> = sqlx::query_as(
        "SELECT id, equipment_id, (extract(epoch from updated_at) * 1000000)::bigint \
         FROM maintenance_plans WHERE year = $1 AND equipment_id = ANY($2) FOR UPDATE",
    )
    .bind(year)
    .bind(&ids)
    .fetch_all(&mut *tx)
    .await?;
    let mut plan_of: HashMap<Uuid, (Uuid, i64)> =
        existing.into_iter().map(|(pid, eid, v)| (eid, (pid, v))).collect();

    // 3. Phát hiện người khác đã sửa trong lúc bạn đang chỉnh
    let stale: Vec<String> = items
        .iter()
        .filter(|it| plan_of.get(&it.id).map(|(_, v)| *v).unwrap_or(0) != it.version)
        .map(|it| codes[&it.id].clone())
        .collect();
    if !stale.is_empty() {
        return Err(ServiceError::Conflict(format!(
            "Kế hoạch năm {year} của {} thiết bị vừa được người khác thay đổi ({}). \
             Hãy hủy thay đổi, tải lại trang rồi làm lại.",
            stale.len(),
            conflict_codes(stale)
        )));
    }

    // 4. Tạo kế hoạch cho thiết bị chưa có (và có ít nhất một tháng được chọn)
    let missing: Vec<Uuid> = items
        .iter()
        .filter(|it| !plan_of.contains_key(&it.id) && !it.months.is_empty())
        .map(|it| it.id)
        .collect();
    if !missing.is_empty() {
        let created = sqlx::query_as::<_, (Uuid, Uuid)>(
            "INSERT INTO maintenance_plans (equipment_id, year, source) \
             SELECT e, $2::int4, 'MANUAL' FROM UNNEST($1::uuid[]) AS e RETURNING id, equipment_id",
        )
        .bind(&missing)
        .bind(year)
        .fetch_all(&mut *tx)
        .await;
        let created = match created {
            Ok(rows) => rows,
            // Có người vừa tạo kế hoạch cho cùng thiết bị: chỉ mục duy nhất của database chặn lại
            Err(sqlx::Error::Database(db)) if db.is_unique_violation() => {
                return Err(ServiceError::Conflict(
                    "Có người vừa tạo kế hoạch cho một trong các thiết bị này. Hãy tải lại trang rồi làm lại."
                        .to_string(),
                ));
            }
            Err(e) => return Err(e.into()),
        };
        for (pid, eid) in created {
            plan_of.insert(eid, (pid, 0));
        }
    }

    // 5. Các tháng hiện có của những kế hoạch này
    let plan_ids: Vec<Uuid> = plan_of.values().map(|(pid, _)| *pid).collect();
    let current_rows: Vec<(Uuid, i16)> =
        sqlx::query_as("SELECT plan_id, month FROM plan_months WHERE plan_id = ANY($1)")
            .bind(&plan_ids)
            .fetch_all(&mut *tx)
            .await?;
    let mut current: HashMap<Uuid, Vec<i16>> = HashMap::new();
    for (pid, month) in current_rows {
        current.entry(pid).or_default().push(month);
    }

    // 6. Tính phần chênh lệch của từng thiết bị
    let mut delete_plans: Vec<Uuid> = Vec::new();
    let mut delete_months: Vec<i16> = Vec::new();
    let mut insert_plans: Vec<Uuid> = Vec::new();
    let mut insert_months: Vec<i16> = Vec::new();
    let mut touched: Vec<Uuid> = Vec::new();

    let mut hist_entity: Vec<Uuid> = Vec::new();
    let mut hist_summary: Vec<String> = Vec::new();
    let mut hist_before: Vec<String> = Vec::new();
    let mut hist_after: Vec<String> = Vec::new();

    let (mut total_added, mut total_removed) = (0usize, 0usize);

    for it in &items {
        let Some((plan_id, _)) = plan_of.get(&it.id).copied() else {
            continue; // thiết bị chưa có kế hoạch và không chọn tháng nào: không có gì để lưu
        };
        let mut before = current.get(&plan_id).cloned().unwrap_or_default();
        before.sort_unstable();
        let (added, removed) = diff_months(&before, &it.months);
        if added.is_empty() && removed.is_empty() {
            continue;
        }

        for &m in &removed {
            delete_plans.push(plan_id);
            delete_months.push(m);
        }
        for &m in &added {
            insert_plans.push(plan_id);
            insert_months.push(m);
        }
        touched.push(plan_id);
        total_added += added.len();
        total_removed += removed.len();

        let mut parts = Vec::new();
        if !added.is_empty() {
            parts.push(format!("thêm {}", month_list(&added)));
        }
        if !removed.is_empty() {
            parts.push(format!("bỏ {}", month_list(&removed)));
        }
        hist_entity.push(it.id);
        hist_summary.push(format!(
            "Sửa kế hoạch năm {year} của {}: {}",
            codes[&it.id],
            parts.join("; ")
        ));
        hist_before.push(json!({ "year": year, "months": before }).to_string());
        hist_after.push(json!({ "year": year, "months": it.months }).to_string());
    }

    if touched.is_empty() {
        return Err(ServiceError::Invalid("Không có thay đổi nào để lưu.".to_string()));
    }

    // 7. Ghi: mỗi loại thao tác một câu lệnh
    if !delete_plans.is_empty() {
        sqlx::query(
            "DELETE FROM plan_months pm USING UNNEST($1::uuid[], $2::int2[]) AS d(plan_id, month) \
             WHERE pm.plan_id = d.plan_id AND pm.month = d.month",
        )
        .bind(&delete_plans)
        .bind(&delete_months)
        .execute(&mut *tx)
        .await?;
    }
    if !insert_plans.is_empty() {
        sqlx::query("INSERT INTO plan_months (plan_id, month) SELECT * FROM UNNEST($1::uuid[], $2::int2[])")
            .bind(&insert_plans)
            .bind(&insert_months)
            .execute(&mut *tx)
            .await?;
    }
    // Cập nhật nhẹ để trigger đổi updated_at: đó chính là "phiên bản" của kế hoạch
    sqlx::query("UPDATE maintenance_plans SET source = source WHERE id = ANY($1)")
        .bind(&touched)
        .execute(&mut *tx)
        .await?;

    sqlx::query(
        "INSERT INTO maintenance_history (user_id, entity_type, entity_id, action, summary, before_data, after_data) \
         SELECT $1, 'equipment', t.entity_id, 'UPDATE', t.summary, t.before_data::jsonb, t.after_data::jsonb \
         FROM UNNEST($2::uuid[], $3::text[], $4::text[], $5::text[]) \
              AS t(entity_id, summary, before_data, after_data)",
    )
    .bind(actor)
    .bind(&hist_entity)
    .bind(&hist_summary)
    .bind(&hist_before)
    .bind(&hist_after)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(SaveOutcome {
        devices: touched.len(),
        added: total_added,
        removed: total_removed,
    })
}

// ---------------------------------------------------------------------------
// Sao chép kế hoạch từ năm này sang năm khác
// ---------------------------------------------------------------------------

/// Số thiết bị và số lượt bảo trì SẼ được sao chép: thiết bị có kế hoạch ở năm nguồn
/// nhưng chưa có kế hoạch ở năm đích. $1 = năm nguồn, $2 = năm đích.
const COPY_PENDING_SQL: &str = "
SELECT count(*)::bigint, coalesce(sum(cnt), 0)::bigint FROM (
  SELECT (SELECT count(*) FROM plan_months m WHERE m.plan_id = p.id) AS cnt
  FROM maintenance_plans p
  JOIN equipment e ON e.id = p.equipment_id AND e.deleted_at IS NULL
  WHERE p.year = $1::int4
    AND NOT EXISTS (
      SELECT 1 FROM maintenance_plans q WHERE q.equipment_id = p.equipment_id AND q.year = $2::int4
    )
) s";

const COPY_SQL: &str = "
WITH src AS (
  SELECT p.equipment_id, p.id AS plan_id
  FROM maintenance_plans p
  JOIN equipment e ON e.id = p.equipment_id AND e.deleted_at IS NULL
  WHERE p.year = $1::int4
    AND NOT EXISTS (
      SELECT 1 FROM maintenance_plans q WHERE q.equipment_id = p.equipment_id AND q.year = $2::int4
    )
), ins AS (
  INSERT INTO maintenance_plans (equipment_id, year, source)
  SELECT equipment_id, $2::int4, 'COPIED' FROM src
  RETURNING id, equipment_id
)
INSERT INTO plan_months (plan_id, month)
SELECT ins.id, m.month
FROM ins
JOIN src ON src.equipment_id = ins.equipment_id
JOIN plan_months m ON m.plan_id = src.plan_id";

pub async fn preview_copy(pool: &PgPool, from_year: i32, to_year: i32) -> Result<CopyPreview, sqlx::Error> {
    let (will_copy_devices, will_copy_marks): (i64, i64) = sqlx::query_as(COPY_PENDING_SQL)
        .bind(from_year)
        .bind(to_year)
        .fetch_one(pool)
        .await?;
    let (source_plans, already_in_target): (i64, i64) = sqlx::query_as(
        "SELECT \
           (SELECT count(*) FROM maintenance_plans p \
              JOIN equipment e ON e.id = p.equipment_id AND e.deleted_at IS NULL WHERE p.year = $1::int4), \
           (SELECT count(*) FROM maintenance_plans p \
              JOIN equipment e ON e.id = p.equipment_id AND e.deleted_at IS NULL WHERE p.year = $2::int4)",
    )
    .bind(from_year)
    .bind(to_year)
    .fetch_one(pool)
    .await?;

    Ok(CopyPreview {
        from_year,
        to_year,
        source_plans,
        will_copy_devices,
        will_copy_marks,
        already_in_target,
    })
}

/// Sao chép kế hoạch. Trả về (số thiết bị, số lượt bảo trì). Không bao giờ ghi đè kế hoạch đã có.
pub async fn copy(pool: &PgPool, actor: Uuid, from_year: i32, to_year: i32) -> Result<(i64, i64), ServiceError> {
    if !(2000..=2100).contains(&from_year) || !(2000..=2100).contains(&to_year) {
        return Err(ServiceError::Invalid("Năm không hợp lệ.".to_string()));
    }
    if from_year == to_year {
        return Err(ServiceError::Invalid("Năm nguồn và năm đích phải khác nhau.".to_string()));
    }

    let mut tx = pool.begin().await?;
    let (devices, marks): (i64, i64) = sqlx::query_as(COPY_PENDING_SQL)
        .bind(from_year)
        .bind(to_year)
        .fetch_one(&mut *tx)
        .await?;
    if devices == 0 {
        return Err(ServiceError::Invalid(format!(
            "Không có thiết bị nào cần sao chép từ năm {from_year} sang năm {to_year}."
        )));
    }

    let result = sqlx::query(COPY_SQL)
        .bind(from_year)
        .bind(to_year)
        .execute(&mut *tx)
        .await;
    match result {
        Ok(_) => {}
        Err(sqlx::Error::Database(db)) if db.is_unique_violation() => {
            return Err(ServiceError::Conflict(format!(
                "Có người vừa tạo kế hoạch năm {to_year}. Hãy tải lại trang rồi thử lại."
            )));
        }
        Err(e) => return Err(e.into()),
    }

    sqlx::query(
        "INSERT INTO maintenance_history (user_id, entity_type, action, summary, after_data) \
         VALUES ($1, 'annual_plan', 'CREATE', $2, $3)",
    )
    .bind(actor)
    .bind(format!(
        "Sao chép kế hoạch năm {from_year} sang năm {to_year}: {devices} thiết bị, {marks} lượt bảo trì"
    ))
    .bind(json!({ "from_year": from_year, "to_year": to_year, "devices": devices, "marks": marks }))
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok((devices, marks))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(id: &str, version: i64, months: Vec<i16>) -> PlanChange {
        PlanChange { equipment_id: id.to_string(), plan_version: version, months }
    }

    const ID_A: &str = "11111111-1111-1111-1111-111111111111";
    const ID_B: &str = "22222222-2222-2222-2222-222222222222";

    #[test]
    fn valid_changes_are_normalized() {
        let out = validate_changes(2027, &[change(ID_A, 5, vec![7, 1, 7, 4])]).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].months, vec![1, 4, 7]); // đã sắp xếp và bỏ trùng
        assert_eq!(out[0].version, 5);
        // Bỏ hết các tháng là hợp lệ (xóa sạch kế hoạch của thiết bị)
        assert!(validate_changes(2027, &[change(ID_A, 5, vec![])]).is_ok());
    }

    #[test]
    fn invalid_changes_are_rejected() {
        assert!(validate_changes(1999, &[change(ID_A, 0, vec![1])]).is_err()); // năm
        assert!(validate_changes(2027, &[]).is_err()); // rỗng
        assert!(validate_changes(2027, &[change("không-phải-uuid", 0, vec![1])]).is_err());
        assert!(validate_changes(2027, &[change(ID_A, 0, vec![0])]).is_err()); // tháng 0
        assert!(validate_changes(2027, &[change(ID_A, 0, vec![13])]).is_err()); // tháng 13
        // Trùng thiết bị
        assert!(validate_changes(2027, &[change(ID_A, 0, vec![1]), change(ID_A, 0, vec![2])]).is_err());
        // Hai thiết bị khác nhau thì được
        assert!(validate_changes(2027, &[change(ID_A, 0, vec![1]), change(ID_B, 0, vec![2])]).is_ok());
    }

    #[test]
    fn conflict_message_lists_few_codes() {
        let codes: Vec<String> = (1..=7).map(|i| format!("A000{i}")).collect();
        let text = conflict_codes(codes);
        assert!(text.starts_with("A0001, A0002"));
        assert!(text.ends_with("và 2 thiết bị khác"));
    }
}