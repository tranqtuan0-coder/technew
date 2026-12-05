use std::collections::{HashMap, HashSet};

use chrono::{Duration, NaiveDate};
use serde_json::{json, Value};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use super::equipment::ServiceError;
use crate::api::execution::{status_label, BulkItem};

pub const STATUSES: [&str; 4] = ["PLANNED", "IN_PROGRESS", "COMPLETED", "CANCELLED"];
const BULK_STATUSES: [&str; 3] = ["COMPLETED", "IN_PROGRESS", "CANCELLED"];
const MAX_NOTE_LEN: usize = 1000;
const MAX_BULK: usize = 500;

/// Hạn của một lịch tuần: Chủ nhật cuối tuần, nhưng không vượt qua 31/12 của năm ISO.
/// (Tuần 53/2026 kết thúc ngày 03/01/2027 nhưng có hạn là 31/12/2026, để năm của hạn luôn khớp năm của lịch.)
/// Phải khớp với biểu thức LEAST(...) trong api/execution.rs.
pub fn due_date(week_year: i32, week_start: NaiveDate) -> NaiveDate {
    let week_end = week_start + Duration::days(6);
    match NaiveDate::from_ymd_opt(week_year, 12, 31) {
        Some(year_end) if year_end < week_end => year_end,
        _ => week_end,
    }
}

/// Ngày hôm nay theo giờ Việt Nam (do database tính).
pub async fn today(pool: &PgPool) -> Result<NaiveDate, sqlx::Error> {
    sqlx::query_scalar("SELECT (now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date")
        .fetch_one(pool)
        .await
}

// ---------------------------------------------------------------------------
// Kiểm tra dữ liệu (logic thuần, có test)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct ExecInput {
    pub status: String,
    pub actual_date: Option<NaiveDate>,
    pub assignee: Option<Uuid>,
    pub note: Option<String>,
}

fn parse_date(text: &str, today: NaiveDate) -> Result<Option<NaiveDate>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let date = NaiveDate::parse_from_str(text, "%Y-%m-%d")
        .map_err(|_| "Ngày thực tế không hợp lệ.".to_string())?;
    if date > today {
        return Err("Ngày thực tế không được ở tương lai.".to_string());
    }
    if let Some(earliest) = NaiveDate::from_ymd_opt(2000, 1, 1) {
        if date < earliest {
            return Err("Ngày thực tế không hợp lệ.".to_string());
        }
    }
    Ok(Some(date))
}

fn parse_assignee(text: &str) -> Result<Option<Uuid>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    text.parse::<Uuid>()
        .map(Some)
        .map_err(|_| "Người phụ trách không hợp lệ.".to_string())
}

fn clean_note(note: &str) -> Result<Option<String>, String> {
    let note = note.trim();
    if note.is_empty() {
        return Ok(None);
    }
    if note.chars().count() > MAX_NOTE_LEN {
        return Err(format!("Ghi chú tối đa {MAX_NOTE_LEN} ký tự."));
    }
    Ok(Some(note.to_string()))
}

/// Kiểm tra dữ liệu khi cập nhật kết quả của một lịch.
/// "Hoàn thành" bắt buộc có ngày thực tế; "Đã lên kế hoạch" và "Đã hủy" không có ngày thực tế.
pub fn validate_input(
    status: &str,
    actual_date: &str,
    assignee: &str,
    note: &str,
    today: NaiveDate,
) -> Result<ExecInput, String> {
    if !STATUSES.contains(&status) {
        return Err("Trạng thái không hợp lệ.".to_string());
    }
    let date = parse_date(actual_date, today)?;
    let actual = match status {
        "COMPLETED" => Some(date.ok_or("Hãy nhập ngày thực tế khi đánh dấu hoàn thành.")?),
        "IN_PROGRESS" => date,
        _ => None,
    };
    Ok(ExecInput {
        status: status.to_string(),
        actual_date: actual,
        assignee: parse_assignee(assignee)?,
        note: clean_note(note)?,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateMode {
    /// Ngày thực tế = hạn của từng lịch (nhưng không quá hôm nay).
    Due,
    /// Một ngày cụ thể cho cả lượt.
    Fixed(NaiveDate),
}

#[derive(Clone, Debug, PartialEq)]
pub struct BulkParams {
    pub status: String,
    pub mode: DateMode,
    pub assignee: Option<Uuid>,
    pub note: Option<String>,
}

pub fn validate_bulk(
    status: &str,
    date_mode: &str,
    fixed_date: &str,
    assignee: &str,
    note: &str,
    today: NaiveDate,
) -> Result<BulkParams, String> {
    if !BULK_STATUSES.contains(&status) {
        return Err("Cập nhật hàng loạt chỉ hỗ trợ: Hoàn thành, Đang thực hiện, Đã hủy.".to_string());
    }
    let mode = if status == "COMPLETED" {
        match date_mode {
            "due" => DateMode::Due,
            "fixed" => DateMode::Fixed(
                parse_date(fixed_date, today)?.ok_or("Hãy nhập ngày thực tế.")?,
            ),
            _ => return Err("Cách chọn ngày thực tế không hợp lệ.".to_string()),
        }
    } else {
        DateMode::Due // không dùng đến
    };
    Ok(BulkParams {
        status: status.to_string(),
        mode,
        assignee: parse_assignee(assignee)?,
        note: clean_note(note)?,
    })
}

/// Ngày thực tế của một lịch khi cập nhật hàng loạt (chỉ có ý nghĩa với "Hoàn thành").
pub fn actual_for(params: &BulkParams, due: NaiveDate, today: NaiveDate) -> Option<NaiveDate> {
    if params.status != "COMPLETED" {
        return None;
    }
    Some(match params.mode {
        DateMode::Due => due.min(today),
        DateMode::Fixed(date) => date,
    })
}

fn parse_items(items: &[BulkItem]) -> Result<Vec<(Uuid, i64)>, String> {
    if items.is_empty() {
        return Err("Chưa chọn lịch nào.".to_string());
    }
    if items.len() > MAX_BULK {
        return Err(format!("Mỗi lần chỉ cập nhật tối đa {MAX_BULK} lịch."));
    }
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let id = item
            .schedule_id
            .parse::<Uuid>()
            .map_err(|_| "Mã lịch không hợp lệ.".to_string())?;
        if !seen.insert(id) {
            return Err("Một lịch xuất hiện hai lần trong yêu cầu.".to_string());
        }
        out.push((id, item.version));
    }
    Ok(out)
}

fn code_list(mut codes: Vec<String>) -> String {
    codes.sort();
    codes.dedup();
    let total = codes.len();
    let shown: Vec<String> = codes.into_iter().take(5).collect();
    let more = if total > 5 { format!(" và {} thiết bị khác", total - 5) } else { String::new() };
    format!("{}{more}", shown.join(", "))
}

fn summary_text(code: &str, week: i16, year: i32, status: &str, actual: Option<NaiveDate>) -> String {
    let mut text = format!(
        "Cập nhật kết quả bảo trì {code} · Tuần {week}/{year}: {}",
        status_label(status)
    );
    if let Some(d) = actual {
        text.push_str(&format!(" (ngày {})", d.format("%d/%m/%Y")));
    }
    text
}

fn exec_json(status: &str, actual: Option<NaiveDate>, assignee: Option<Uuid>, note: &Option<String>) -> Value {
    json!({
        "status": status,
        "actual_date": actual.map(|d| d.to_string()),
        "assignee_id": assignee.map(|u| u.to_string()),
        "note": note,
    })
}

async fn ensure_assignee(conn: &mut PgConnection, assignee: Option<Uuid>) -> Result<(), ServiceError> {
    if let Some(id) = assignee {
        let ok: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE id = $1 AND is_active)")
                .bind(id)
                .fetch_one(conn)
                .await?;
        if !ok {
            return Err(ServiceError::Invalid(
                "Người phụ trách không tồn tại hoặc đã bị khóa.".to_string(),
            ));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Cập nhật một lịch
// ---------------------------------------------------------------------------

/// Cập nhật kết quả của một lịch tuần. `version` là phiên bản lúc người dùng mở form (0 nếu chưa có bản ghi).
/// Trả về thông báo thành công.
pub async fn save_one(
    pool: &PgPool,
    actor: Uuid,
    schedule_id: Uuid,
    version: i64,
    input: &ExecInput,
) -> Result<String, ServiceError> {
    let mut tx = pool.begin().await?;

    // Khóa lịch tuần trước: mọi thao tác ghi kết quả của lịch này đều xếp hàng ở đây
    type SchedRow = (Uuid, String, i32, i16, NaiveDate);
    let sched: Option<SchedRow> = sqlx::query_as(
        "SELECT s.equipment_id, e.code, s.week_year, s.iso_week, s.week_start \
         FROM maintenance_schedules s \
         JOIN equipment e ON e.id = s.equipment_id AND e.deleted_at IS NULL \
         WHERE s.id = $1 FOR UPDATE OF s",
    )
    .bind(schedule_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((equipment_id, code, week_year, iso_week, week_start)) = sched else {
        return Err(ServiceError::NotFound);
    };
    let planned = due_date(week_year, week_start);

    ensure_assignee(&mut tx, input.assignee).await?;

    type ExecRow = (Uuid, String, Option<NaiveDate>, Option<Uuid>, Option<String>, i64);
    let existing: Option<ExecRow> = sqlx::query_as(
        "SELECT id, status, actual_date, assignee_id, note, \
                (extract(epoch from updated_at) * 1000000)::bigint \
         FROM maintenance_executions WHERE schedule_id = $1 FOR UPDATE",
    )
    .bind(schedule_id)
    .fetch_optional(&mut *tx)
    .await?;

    let stale = || {
        ServiceError::Conflict(
            "Kết quả của lịch này vừa được người khác thay đổi. Hãy tải lại trang để xem dữ liệu mới nhất rồi thử lại."
                .to_string(),
        )
    };

    let action;
    let before: Option<Value>;
    match existing {
        Some((exec_id, status, actual, assignee, note, current_version)) => {
            if current_version != version {
                return Err(stale());
            }
            if status == input.status
                && actual == input.actual_date
                && assignee == input.assignee
                && note == input.note
            {
                return Err(ServiceError::Invalid("Không có thay đổi nào để lưu.".to_string()));
            }
            sqlx::query(
                "UPDATE maintenance_executions \
                 SET status = $2, actual_date = $3, assignee_id = $4, note = $5 WHERE id = $1",
            )
            .bind(exec_id)
            .bind(&input.status)
            .bind(input.actual_date)
            .bind(input.assignee)
            .bind(&input.note)
            .execute(&mut *tx)
            .await?;
            action = "UPDATE";
            before = Some(exec_json(&status, actual, assignee, &note));
        }
        None => {
            if version != 0 {
                return Err(stale());
            }
            if input.status == "PLANNED" && input.assignee.is_none() && input.note.is_none() {
                return Err(ServiceError::Invalid("Không có thay đổi nào để lưu.".to_string()));
            }
            sqlx::query(
                "INSERT INTO maintenance_executions \
                     (equipment_id, schedule_id, planned_date, actual_date, status, assignee_id, note) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7)",
            )
            .bind(equipment_id)
            .bind(schedule_id)
            .bind(planned)
            .bind(input.actual_date)
            .bind(&input.status)
            .bind(input.assignee)
            .bind(&input.note)
            .execute(&mut *tx)
            .await?;
            action = "CREATE";
            before = None;
        }
    }

    let summary = summary_text(&code, iso_week, week_year, &input.status, input.actual_date);
    sqlx::query(
        "INSERT INTO maintenance_history (user_id, entity_type, entity_id, action, summary, before_data, after_data) \
         VALUES ($1, 'equipment', $2, $3, $4, $5, $6)",
    )
    .bind(actor)
    .bind(equipment_id)
    .bind(action)
    .bind(&summary)
    .bind(before)
    .bind(Some(exec_json(&input.status, input.actual_date, input.assignee, &input.note)))
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(format!(
        "Đã cập nhật kết quả của {code} (Tuần {iso_week}/{week_year}): {}",
        status_label(&input.status)
    ))
}

// ---------------------------------------------------------------------------
// Cập nhật hàng loạt
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct BulkOutcome {
    pub updated: usize,
    pub skipped: usize,
}

pub async fn bulk(
    pool: &PgPool,
    actor: Uuid,
    items: &[BulkItem],
    params: &BulkParams,
    today: NaiveDate,
) -> Result<BulkOutcome, ServiceError> {
    let parsed = parse_items(items).map_err(ServiceError::Invalid)?;
    let ids: Vec<Uuid> = parsed.iter().map(|(id, _)| *id).collect();
    let mut tx = pool.begin().await?;

    // 1. Khóa các lịch tuần được chọn
    type SchedRow = (Uuid, Uuid, String, i32, i16, NaiveDate);
    let sched_rows: Vec<SchedRow> = sqlx::query_as(
        "SELECT s.id, s.equipment_id, e.code, s.week_year, s.iso_week, s.week_start \
         FROM maintenance_schedules s \
         JOIN equipment e ON e.id = s.equipment_id AND e.deleted_at IS NULL \
         WHERE s.id = ANY($1) FOR UPDATE OF s",
    )
    .bind(&ids)
    .fetch_all(&mut *tx)
    .await?;
    if sched_rows.len() != ids.len() {
        return Err(ServiceError::Conflict(
            "Có lịch không còn tồn tại hoặc thiết bị đã bị ẩn. Hãy bỏ chọn và tải lại trang.".to_string(),
        ));
    }
    let sched: HashMap<Uuid, SchedRow> = sched_rows.into_iter().map(|r| (r.0, r)).collect();

    // 2. Các kết quả đã có
    type ExecRow = (Uuid, String, Option<NaiveDate>, i64);
    let exec_rows: Vec<ExecRow> = sqlx::query_as(
        "SELECT schedule_id, status, actual_date, (extract(epoch from updated_at) * 1000000)::bigint \
         FROM maintenance_executions WHERE schedule_id = ANY($1) FOR UPDATE",
    )
    .bind(&ids)
    .fetch_all(&mut *tx)
    .await?;
    let existing: HashMap<Uuid, (String, Option<NaiveDate>, i64)> = exec_rows
        .into_iter()
        .map(|(sid, status, actual, version)| (sid, (status, actual, version)))
        .collect();

    // 3. Phát hiện người khác đã thay đổi kết quả trong lúc bạn đang chọn
    let stale: Vec<String> = parsed
        .iter()
        .filter(|(id, version)| existing.get(id).map(|e| e.2).unwrap_or(0) != *version)
        .map(|(id, _)| sched[id].2.clone())
        .collect();
    if !stale.is_empty() {
        return Err(ServiceError::Conflict(format!(
            "Kết quả của {} lịch vừa được người khác thay đổi ({}). Hãy bỏ chọn, tải lại trang rồi làm lại.",
            stale.len(),
            code_list(stale)
        )));
    }

    ensure_assignee(&mut tx, params.assignee).await?;

    // 4. Lập danh sách cần ghi (bỏ qua những lịch đã đúng trạng thái này và không có gì thêm)
    let mut equipment_ids: Vec<Uuid> = Vec::new();
    let mut schedule_ids: Vec<Uuid> = Vec::new();
    let mut planned_dates: Vec<NaiveDate> = Vec::new();
    let mut actual_dates: Vec<Option<NaiveDate>> = Vec::new();

    let mut hist_entity: Vec<Uuid> = Vec::new();
    let mut hist_action: Vec<String> = Vec::new();
    let mut hist_summary: Vec<String> = Vec::new();
    let mut hist_before: Vec<Option<String>> = Vec::new();
    let mut hist_after: Vec<String> = Vec::new();
    let mut skipped = 0usize;

    for (id, _) in &parsed {
        let (_, equipment_id, code, week_year, iso_week, week_start) = &sched[id];
        let due = due_date(*week_year, *week_start);
        let actual = actual_for(params, due, today);
        let prior = existing.get(id);

        if let Some((status, prior_actual, _)) = prior {
            if *status == params.status
                && *prior_actual == actual
                && params.assignee.is_none()
                && params.note.is_none()
            {
                skipped += 1;
                continue;
            }
        }

        equipment_ids.push(*equipment_id);
        schedule_ids.push(*id);
        planned_dates.push(due);
        actual_dates.push(actual);

        hist_entity.push(*equipment_id);
        hist_action.push(if prior.is_some() { "UPDATE" } else { "CREATE" }.to_string());
        hist_summary.push(summary_text(code, *iso_week, *week_year, &params.status, actual));
        hist_before.push(prior.map(|(status, prior_actual, _)| {
            exec_json(status, *prior_actual, None, &None).to_string()
        }));
        hist_after.push(exec_json(&params.status, actual, params.assignee, &params.note).to_string());
    }
    if schedule_ids.is_empty() {
        return Err(ServiceError::Invalid(
            "Không có thay đổi nào để lưu: các lịch đã chọn đã ở trạng thái này.".to_string(),
        ));
    }

    // 5. Ghi: thêm mới hoặc cập nhật nếu đã có. Người phụ trách và ghi chú để trống thì giữ giá trị cũ.
    sqlx::query(
        "INSERT INTO maintenance_executions \
             (equipment_id, schedule_id, planned_date, actual_date, status, assignee_id, note) \
         SELECT t.equipment_id, t.schedule_id, t.planned_date, t.actual_date, $5::text, $6::uuid, $7::text \
         FROM UNNEST($1::uuid[], $2::uuid[], $3::date[], $4::date[]) \
              AS t(equipment_id, schedule_id, planned_date, actual_date) \
         ON CONFLICT (schedule_id) WHERE schedule_id IS NOT NULL DO UPDATE SET \
             actual_date = EXCLUDED.actual_date, \
             status = EXCLUDED.status, \
             assignee_id = COALESCE(EXCLUDED.assignee_id, maintenance_executions.assignee_id), \
             note = COALESCE(EXCLUDED.note, maintenance_executions.note)",
    )
    .bind(&equipment_ids)
    .bind(&schedule_ids)
    .bind(&planned_dates)
    .bind(&actual_dates)
    .bind(&params.status)
    .bind(params.assignee)
    .bind(&params.note)
    .execute(&mut *tx)
    .await?;

    // 6. Nhật ký: mỗi lịch một dòng
    sqlx::query(
        "INSERT INTO maintenance_history (user_id, entity_type, entity_id, action, summary, before_data, after_data) \
         SELECT $1, 'equipment', t.entity_id, t.action, t.summary, t.before_data::jsonb, t.after_data::jsonb \
         FROM UNNEST($2::uuid[], $3::text[], $4::text[], $5::text[], $6::text[]) \
              AS t(entity_id, action, summary, before_data, after_data)",
    )
    .bind(actor)
    .bind(&hist_entity)
    .bind(&hist_action)
    .bind(&hist_summary)
    .bind(&hist_before)
    .bind(&hist_after)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(BulkOutcome { updated: schedule_ids.len(), skipped })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    const TODAY: (i32, u32, u32) = (2026, 11, 18);

    fn today() -> NaiveDate {
        date(TODAY.0, TODAY.1, TODAY.2)
    }

    #[test]
    fn due_date_is_week_end_clipped_to_year_end() {
        assert_eq!(due_date(2026, date(2026, 10, 12)), date(2026, 10, 18));
        assert_eq!(due_date(2026, date(2026, 9, 28)), date(2026, 10, 4));
        // Tuần 53/2026 kết thúc 03/01/2027 nhưng hạn là 31/12/2026
        assert_eq!(due_date(2026, date(2026, 12, 28)), date(2026, 12, 31));
        assert_eq!(due_date(2027, date(2027, 1, 4)), date(2027, 1, 10));
    }

    #[test]
    fn completed_requires_a_real_past_date() {
        let ok = validate_input("COMPLETED", "2026-10-04", "", "", today()).unwrap();
        assert_eq!(ok.actual_date, Some(date(2026, 10, 4)));
        assert!(validate_input("COMPLETED", "", "", "", today()).is_err()); // thiếu ngày
        assert!(validate_input("COMPLETED", "2026-11-19", "", "", today()).is_err()); // tương lai
        assert!(validate_input("COMPLETED", "04/10/2026", "", "", today()).is_err()); // sai định dạng
        assert!(validate_input("COMPLETED", "2026-11-18", "", "", today()).is_ok()); // hôm nay thì được
    }

    #[test]
    fn date_is_dropped_for_planned_and_cancelled() {
        assert_eq!(validate_input("PLANNED", "2026-10-04", "", "", today()).unwrap().actual_date, None);
        assert_eq!(validate_input("CANCELLED", "2026-10-04", "", "", today()).unwrap().actual_date, None);
        assert_eq!(validate_input("IN_PROGRESS", "", "", "", today()).unwrap().actual_date, None);
        assert_eq!(
            validate_input("IN_PROGRESS", "2026-11-01", "", "", today()).unwrap().actual_date,
            Some(date(2026, 11, 1))
        );
    }

    #[test]
    fn rejects_bad_status_assignee_and_note() {
        assert!(validate_input("OVERDUE", "", "", "", today()).is_err()); // trạng thái tính toán, không lưu
        assert!(validate_input("PLANNED", "", "không-phải-uuid", "", today()).is_err());
        assert!(validate_input("PLANNED", "", "", &"x".repeat(1001), today()).is_err());
        let blank = validate_input("PLANNED", "", "", "   ", today()).unwrap();
        assert_eq!(blank.note, None);
        let ok = validate_input("PLANNED", "", "11111111-1111-1111-1111-111111111111", "  ghi chú  ", today()).unwrap();
        assert!(ok.assignee.is_some());
        assert_eq!(ok.note.as_deref(), Some("ghi chú"));
    }

    #[test]
    fn bulk_validation() {
        assert_eq!(
            validate_bulk("COMPLETED", "due", "", "", "", today()).unwrap().mode,
            DateMode::Due
        );
        assert_eq!(
            validate_bulk("COMPLETED", "fixed", "2026-11-01", "", "", today()).unwrap().mode,
            DateMode::Fixed(date(2026, 11, 1))
        );
        assert!(validate_bulk("COMPLETED", "fixed", "", "", "", today()).is_err());
        assert!(validate_bulk("COMPLETED", "fixed", "2027-01-01", "", "", today()).is_err());
        assert!(validate_bulk("COMPLETED", "khác", "", "", "", today()).is_err());
        assert!(validate_bulk("PLANNED", "due", "", "", "", today()).is_err());
        assert!(validate_bulk("CANCELLED", "", "", "", "", today()).is_ok()); // không cần chọn cách đặt ngày
    }

    #[test]
    fn bulk_actual_dates() {
        let due_mode = validate_bulk("COMPLETED", "due", "", "", "", today()).unwrap();
        assert_eq!(actual_for(&due_mode, date(2026, 10, 4), today()), Some(date(2026, 10, 4)));
        // Hạn chưa tới thì không được đặt ngày thực tế ở tương lai
        assert_eq!(actual_for(&due_mode, date(2026, 11, 29), today()), Some(today()));

        let fixed = validate_bulk("COMPLETED", "fixed", "2026-11-01", "", "", today()).unwrap();
        assert_eq!(actual_for(&fixed, date(2026, 10, 4), today()), Some(date(2026, 11, 1)));

        let cancelled = validate_bulk("CANCELLED", "", "", "", "", today()).unwrap();
        assert_eq!(actual_for(&cancelled, date(2026, 10, 4), today()), None);
    }

    #[test]
    fn items_are_checked() {
        let item = |id: &str| BulkItem { schedule_id: id.to_string(), version: 0 };
        let a = "11111111-1111-1111-1111-111111111111";
        let b = "22222222-2222-2222-2222-222222222222";
        assert!(parse_items(&[]).is_err());
        assert!(parse_items(&[item("không-phải-uuid")]).is_err());
        assert!(parse_items(&[item(a), item(a)]).is_err()); // trùng
        assert_eq!(parse_items(&[item(a), item(b)]).unwrap().len(), 2);
    }
}