use std::collections::{HashMap, HashSet};

use chrono::NaiveDate;
use serde_json::json;
use sqlx::types::Uuid;
use sqlx::PgPool;

use super::equipment::ServiceError;
use super::weeks::weeks_of_month;
use crate::api::annual::diff_months;
use crate::api::monthly::{week_list, WeekChange};

const MAX_DEVICES_PER_SAVE: usize = 500;

#[derive(Debug)]
pub struct SaveOutcome {
    pub devices: usize,
    pub added: usize,
    pub removed: usize,
}

#[derive(Debug, PartialEq)]
pub struct Validated {
    pub id: Uuid,
    pub original: Vec<i16>,
    pub weeks: Vec<i16>,
}

fn normalize(values: &[i16]) -> Vec<i16> {
    let mut v = values.to_vec();
    v.sort_unstable();
    v.dedup();
    v
}

pub fn validate_changes(year: i32, month: i32, changes: &[WeekChange]) -> Result<Vec<Validated>, String> {
    if !(2000..=2100).contains(&year) || !(1..=12).contains(&month) {
        return Err("Năm hoặc tháng không hợp lệ.".to_string());
    }
    if changes.is_empty() {
        return Err("Không có thay đổi nào để lưu.".to_string());
    }
    if changes.len() > MAX_DEVICES_PER_SAVE {
        return Err(format!("Mỗi lần chỉ lưu tối đa {MAX_DEVICES_PER_SAVE} thiết bị."));
    }

    // Chỉ chấp nhận các tuần thực sự thuộc tháng này (theo tuần ISO, tính theo ngày thứ Năm)
    let valid: HashSet<i16> = weeks_of_month(year, month as u32).iter().map(|w| w.week).collect();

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
        let original = normalize(&c.original);
        let weeks = normalize(&c.weeks);
        if original.iter().chain(weeks.iter()).any(|w| !valid.contains(w)) {
            return Err("Có tuần không thuộc tháng đã chọn.".to_string());
        }
        out.push(Validated { id, original, weeks });
    }
    Ok(out)
}

fn code_list(mut codes: Vec<String>) -> String {
    codes.sort();
    let total = codes.len();
    let shown: Vec<String> = codes.into_iter().take(5).collect();
    let more = if total > 5 { format!(" và {} thiết bị khác", total - 5) } else { String::new() };
    format!("{}{more}", shown.join(", "))
}

/// Lưu thay đổi lịch tuần của một tháng trong MỘT transaction.
pub async fn save(
    pool: &PgPool,
    actor: Uuid,
    year: i32,
    month: i32,
    changes: &[WeekChange],
) -> Result<SaveOutcome, ServiceError> {
    let items = validate_changes(year, month, changes).map_err(ServiceError::Invalid)?;

    let info = weeks_of_month(year, month as u32);
    let week_nums: Vec<i16> = info.iter().map(|w| w.week).collect();
    let start_of: HashMap<i16, NaiveDate> = info.iter().map(|w| (w.week, w.start)).collect();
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

    // 2. Đọc và KHÓA các lịch hiện có trong tháng này của các thiết bị đang sửa
    let current_rows: Vec<(Uuid, i16)> = sqlx::query_as(
        "SELECT equipment_id, iso_week FROM maintenance_schedules \
         WHERE week_year = $1 AND iso_week = ANY($2) AND equipment_id = ANY($3) FOR UPDATE",
    )
    .bind(year)
    .bind(&week_nums)
    .bind(&ids)
    .fetch_all(&mut *tx)
    .await?;
    let mut current: HashMap<Uuid, Vec<i16>> = HashMap::new();
    for (id, week) in current_rows {
        current.entry(id).or_default().push(week);
    }

    // 3. Phát hiện người khác đã sửa trong lúc bạn đang chỉnh: các tuần thực tế phải đúng như bạn thấy
    let stale: Vec<String> = items
        .iter()
        .filter(|it| normalize(current.get(&it.id).map(Vec::as_slice).unwrap_or(&[])) != it.original)
        .map(|it| codes[&it.id].clone())
        .collect();
    if !stale.is_empty() {
        return Err(ServiceError::Conflict(format!(
            "Lịch tuần tháng {month}/{year} của {} thiết bị vừa được người khác thay đổi ({}). \
             Hãy hủy thay đổi, tải lại trang rồi làm lại.",
            stale.len(),
            code_list(stale)
        )));
    }

    // 4. Tính phần chênh lệch
    let mut del_ids: Vec<Uuid> = Vec::new();
    let mut del_weeks: Vec<i16> = Vec::new();
    let mut ins_ids: Vec<Uuid> = Vec::new();
    let mut ins_weeks: Vec<i16> = Vec::new();
    let mut ins_starts: Vec<NaiveDate> = Vec::new();

    let mut hist_entity: Vec<Uuid> = Vec::new();
    let mut hist_summary: Vec<String> = Vec::new();
    let mut hist_before: Vec<String> = Vec::new();
    let mut hist_after: Vec<String> = Vec::new();
    let (mut total_added, mut total_removed) = (0usize, 0usize);

    for it in &items {
        let (added, removed) = diff_months(&it.original, &it.weeks);
        if added.is_empty() && removed.is_empty() {
            continue;
        }
        for &w in &removed {
            del_ids.push(it.id);
            del_weeks.push(w);
        }
        for &w in &added {
            ins_ids.push(it.id);
            ins_weeks.push(w);
            ins_starts.push(start_of[&w]);
        }
        total_added += added.len();
        total_removed += removed.len();

        let mut parts = Vec::new();
        if !added.is_empty() {
            parts.push(format!("thêm {}", week_list(&added)));
        }
        if !removed.is_empty() {
            parts.push(format!("bỏ {}", week_list(&removed)));
        }
        hist_entity.push(it.id);
        hist_summary.push(format!("Sửa lịch tuần {year} của {}: {}", codes[&it.id], parts.join("; ")));
        hist_before.push(json!({ "year": year, "month": month, "weeks": it.original }).to_string());
        hist_after.push(json!({ "year": year, "month": month, "weeks": it.weeks }).to_string());
    }
    if hist_entity.is_empty() {
        return Err(ServiceError::Invalid("Không có thay đổi nào để lưu.".to_string()));
    }

    // 5. Không cho bỏ lịch đã có kết quả thực hiện gắn vào (để không mất lịch sử thực hiện)
    if !del_ids.is_empty() {
        let blocked: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT e.code \
             FROM UNNEST($1::uuid[], $2::int2[]) AS d(equipment_id, iso_week) \
             JOIN maintenance_schedules s ON s.equipment_id = d.equipment_id \
                                         AND s.week_year = $3::int4 AND s.iso_week = d.iso_week \
             JOIN maintenance_executions x ON x.schedule_id = s.id \
             JOIN equipment e ON e.id = d.equipment_id",
        )
        .bind(&del_ids)
        .bind(&del_weeks)
        .bind(year)
        .fetch_all(&mut *tx)
        .await?;
        if !blocked.is_empty() {
            return Err(ServiceError::Conflict(format!(
                "Không thể bỏ lịch của {} vì đã có kết quả thực hiện gắn với lịch đó.",
                code_list(blocked)
            )));
        }

        sqlx::query(
            "DELETE FROM maintenance_schedules s \
             USING UNNEST($1::uuid[], $2::int2[]) AS d(equipment_id, iso_week) \
             WHERE s.equipment_id = d.equipment_id AND s.iso_week = d.iso_week AND s.week_year = $3::int4",
        )
        .bind(&del_ids)
        .bind(&del_weeks)
        .bind(year)
        .execute(&mut *tx)
        .await?;
    }

    // 6. Thêm các lịch mới (nguồn "MANUAL")
    if !ins_ids.is_empty() {
        let inserted = sqlx::query(
            "INSERT INTO maintenance_schedules (equipment_id, week_year, iso_week, week_start, source) \
             SELECT t.equipment_id, $4::int4, t.iso_week, t.week_start, 'MANUAL' \
             FROM UNNEST($1::uuid[], $2::int2[], $3::date[]) AS t(equipment_id, iso_week, week_start)",
        )
        .bind(&ins_ids)
        .bind(&ins_weeks)
        .bind(&ins_starts)
        .bind(year)
        .execute(&mut *tx)
        .await;
        match inserted {
            Ok(_) => {}
            // Có người vừa thêm đúng lịch đó: chỉ mục duy nhất của database chặn lại
            Err(sqlx::Error::Database(db)) if db.is_unique_violation() => {
                return Err(ServiceError::Conflict(
                    "Có người vừa thêm lịch cho một trong các thiết bị này. Hãy tải lại trang rồi làm lại."
                        .to_string(),
                ));
            }
            Err(e) => return Err(e.into()),
        }
    }

    // 7. Nhật ký thay đổi: mỗi thiết bị một dòng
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
        devices: hist_entity.len(),
        added: total_added,
        removed: total_removed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID_A: &str = "11111111-1111-1111-1111-111111111111";
    const ID_B: &str = "22222222-2222-2222-2222-222222222222";

    fn change(id: &str, original: Vec<i16>, weeks: Vec<i16>) -> WeekChange {
        WeekChange { equipment_id: id.to_string(), original, weeks }
    }

    #[test]
    fn valid_changes_are_normalized() {
        // Tháng 10/2026 gồm các tuần 40 đến 44
        let out = validate_changes(2026, 10, &[change(ID_A, vec![40], vec![42, 41, 42])]).unwrap();
        assert_eq!(out[0].original, vec![40]);
        assert_eq!(out[0].weeks, vec![41, 42]); // đã sắp xếp và bỏ trùng
        // Bỏ hết các tuần là hợp lệ
        assert!(validate_changes(2026, 10, &[change(ID_A, vec![40], vec![])]).is_ok());
    }

    #[test]
    fn rejects_weeks_outside_the_month() {
        // Tuần 45 thuộc tháng 11, không phải tháng 10
        assert!(validate_changes(2026, 10, &[change(ID_A, vec![], vec![45])]).is_err());
        assert!(validate_changes(2026, 10, &[change(ID_A, vec![39], vec![40])]).is_err());
        // Tuần 53 chỉ có trong tháng 12/2026
        assert!(validate_changes(2026, 12, &[change(ID_A, vec![], vec![53])]).is_ok());
        assert!(validate_changes(2026, 11, &[change(ID_A, vec![], vec![53])]).is_err());
    }

    #[test]
    fn rejects_bad_requests() {
        assert!(validate_changes(1999, 10, &[change(ID_A, vec![], vec![40])]).is_err());
        assert!(validate_changes(2026, 13, &[change(ID_A, vec![], vec![40])]).is_err());
        assert!(validate_changes(2026, 10, &[]).is_err());
        assert!(validate_changes(2026, 10, &[change("không-phải-uuid", vec![], vec![40])]).is_err());
        assert!(validate_changes(
            2026,
            10,
            &[change(ID_A, vec![], vec![40]), change(ID_A, vec![], vec![41])]
        )
        .is_err());
        assert!(validate_changes(
            2026,
            10,
            &[change(ID_A, vec![], vec![40]), change(ID_B, vec![], vec![41])]
        )
        .is_ok());
    }
}