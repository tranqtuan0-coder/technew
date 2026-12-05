use std::collections::{HashMap, HashSet};
use std::fmt;

use chrono::NaiveDate;
use serde_json::json;
use sqlx::types::Uuid;
use sqlx::PgPool;

use super::annual::AnnualData;
use super::report::{count, Issue, Severity};
use super::text::key;
use super::weekly::{MatchStatus, Reconciliation, WeeklyData};

#[derive(Debug)]
pub enum ImportError {
    /// Dữ liệu chưa đủ điều kiện để nhập: cần người dùng xử lý trước.
    Blocked(String),
    Db(sqlx::Error),
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImportError::Blocked(msg) => write!(f, "{msg}"),
            ImportError::Db(e) => write!(f, "Lỗi database: {e}"),
        }
    }
}

impl std::error::Error for ImportError {}

impl From<sqlx::Error> for ImportError {
    fn from(e: sqlx::Error) -> Self {
        ImportError::Db(e)
    }
}

fn issues_json(issues: &[Issue]) -> serde_json::Value {
    serde_json::Value::Array(
        issues
            .iter()
            .map(|i| {
                json!({
                    "line": i.line,
                    "severity": format!("{:?}", i.severity),
                    "message": i.message,
                })
            })
            .collect(),
    )
}

// ---------------------------------------------------------------------------
// Kế hoạch năm
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct AnnualOutcome {
    pub groups_created: u64,
    pub equipment_inserted: usize,
    pub equipment_skipped: usize,
    pub plans_created: usize,
    pub plans_skipped: usize,
    pub plan_months_created: usize,
    pub committed: bool,
    pub import_log_id: Uuid,
}

/// Nhập file kế hoạch năm. `commit = false` thì chạy thử: làm đủ mọi bước rồi hoàn tác.
pub async fn import_annual(
    pool: &PgPool,
    data: &AnnualData,
    year: i32,
    file_name: &str,
    user_id: Option<Uuid>,
    commit: bool,
) -> Result<AnnualOutcome, ImportError> {
    let errors = count(&data.issues, Severity::Error);
    if errors > 0 {
        return Err(ImportError::Blocked(format!(
            "File còn {errors} lỗi cần xử lý trước khi nhập (xem báo cáo)"
        )));
    }
    if data.rows.is_empty() {
        return Err(ImportError::Blocked("File không có thiết bị nào để nhập".to_string()));
    }

    // Mọi thao tác dưới đây nằm trong một transaction. Nếu hàm thoát giữa chừng vì lỗi,
    // transaction bị hủy và không có gì được ghi.
    let mut tx = pool.begin().await?;

    // 1. Nhóm thiết bị: lấy từ chính file CSV, nhóm đã có thì giữ nguyên
    let mut group_names: Vec<String> = data.rows.iter().map(|r| r.group.clone()).collect();
    group_names.sort();
    group_names.dedup();
    let groups_created = sqlx::query(
        "INSERT INTO equipment_groups (name) SELECT UNNEST($1::text[]) ON CONFLICT (name) DO NOTHING",
    )
    .bind(&group_names)
    .execute(&mut *tx)
    .await?
    .rows_affected();

    let group_rows: Vec<(Uuid, String)> = sqlx::query_as("SELECT id, name FROM equipment_groups")
        .fetch_all(&mut *tx)
        .await?;
    let group_id: HashMap<String, Uuid> =
        group_rows.into_iter().map(|(id, name)| (name, id)).collect();

    // 2. Thiết bị: chỉ thêm những thiết bị chưa có (so khớp theo ID, không phân biệt hoa thường)
    let existing: Vec<(String,)> =
        sqlx::query_as("SELECT code FROM equipment WHERE deleted_at IS NULL")
            .fetch_all(&mut *tx)
            .await?;
    let existing_keys: HashSet<String> = existing.into_iter().map(|(c,)| key(&c)).collect();

    let new_rows: Vec<_> = data
        .rows
        .iter()
        .filter(|r| !existing_keys.contains(&key(&r.code)))
        .collect();

    if !new_rows.is_empty() {
        let mut codes = Vec::new();
        let mut names = Vec::new();
        let mut group_ids = Vec::new();
        let mut locations = Vec::new();
        let mut model_codes = Vec::new();
        let mut type_labels = Vec::new();
        let mut freq_labels = Vec::new();
        let mut freq_months = Vec::new();
        for r in &new_rows {
            let gid = group_id.get(&r.group).copied().ok_or_else(|| {
                ImportError::Blocked(format!("Không tìm thấy nhóm \"{}\" sau khi tạo", r.group))
            })?;
            codes.push(r.code.clone());
            names.push(r.name.clone());
            group_ids.push(gid);
            locations.push(r.location.clone());
            model_codes.push(r.model_code.clone());
            type_labels.push(r.type_label.clone());
            freq_labels.push(r.frequency_label.clone());
            freq_months.push(r.frequency_months);
        }

        sqlx::query(
            "INSERT INTO equipment \
                 (code, name, group_id, location, model_code, type_label, frequency_label, frequency_months) \
             SELECT code, name, group_id, location, model_code, type_label, frequency_label, frequency_months \
             FROM UNNEST($1::text[], $2::text[], $3::uuid[], $4::text[], $5::text[], $6::text[], $7::text[], $8::int4[]) \
                 AS t(code, name, group_id, location, model_code, type_label, frequency_label, frequency_months)",
        )
        .bind(&codes)
        .bind(&names)
        .bind(&group_ids)
        .bind(&locations)
        .bind(&model_codes)
        .bind(&type_labels)
        .bind(&freq_labels)
        .bind(&freq_months)
        .execute(&mut *tx)
        .await?;
    }

    // Mã nội bộ của mọi thiết bị trong file (cả thiết bị mới thêm lẫn thiết bị đã có)
    let eq_rows: Vec<(Uuid, String)> =
        sqlx::query_as("SELECT id, code FROM equipment WHERE deleted_at IS NULL")
            .fetch_all(&mut *tx)
            .await?;
    let equipment_id: HashMap<String, Uuid> =
        eq_rows.into_iter().map(|(id, code)| (key(&code), id)).collect();

    // 3. Kế hoạch năm: thiết bị nào đã có kế hoạch cho năm này thì KHÔNG ghi đè
    let planned_rows: Vec<(Uuid,)> =
        sqlx::query_as("SELECT equipment_id FROM maintenance_plans WHERE year = $1")
            .bind(year)
            .fetch_all(&mut *tx)
            .await?;
    let planned: HashSet<Uuid> = planned_rows.into_iter().map(|(id,)| id).collect();

    let mut to_plan = Vec::new();
    for r in &data.rows {
        let eid = equipment_id.get(&key(&r.code)).copied().ok_or_else(|| {
            ImportError::Blocked(format!("Không tìm thấy thiết bị {} sau khi nhập", r.code))
        })?;
        if !planned.contains(&eid) {
            to_plan.push((r, eid));
        }
    }
    let plans_skipped = data.rows.len() - to_plan.len();

    let mut plan_months_created = 0;
    if !to_plan.is_empty() {
        let eq_ids: Vec<Uuid> = to_plan.iter().map(|(_, eid)| *eid).collect();
        let created: Vec<(Uuid, Uuid)> = sqlx::query_as(
            "INSERT INTO maintenance_plans (equipment_id, year, source) \
             SELECT e, $2::int4, 'IMPORT' FROM UNNEST($1::uuid[]) AS e \
             RETURNING id, equipment_id",
        )
        .bind(&eq_ids)
        .bind(year)
        .fetch_all(&mut *tx)
        .await?;
        let plan_of: HashMap<Uuid, Uuid> =
            created.into_iter().map(|(pid, eid)| (eid, pid)).collect();

        // 4. Các tháng có kế hoạch (ô "X")
        let mut plan_ids: Vec<Uuid> = Vec::new();
        let mut months: Vec<i16> = Vec::new();
        for (r, eid) in &to_plan {
            let pid = plan_of.get(eid).copied().ok_or_else(|| {
                ImportError::Blocked(format!("Không tạo được kế hoạch cho {}", r.code))
            })?;
            for &m in &r.months {
                plan_ids.push(pid);
                months.push(m as i16);
            }
        }
        plan_months_created = months.len();
        if !months.is_empty() {
            sqlx::query(
                "INSERT INTO plan_months (plan_id, month) SELECT * FROM UNNEST($1::uuid[], $2::int2[])",
            )
            .bind(&plan_ids)
            .bind(&months)
            .execute(&mut *tx)
            .await?;
        }
    }

    // 5. Nhật ký nhập dữ liệu và lịch sử thay đổi
    let inserted = new_rows.len();
    let skipped = data.rows.len() - inserted;
    let import_log_id: Uuid = sqlx::query_scalar(
        "INSERT INTO import_logs \
             (user_id, kind, file_name, plan_year, status, total_rows, inserted_rows, updated_rows, skipped_rows, error_rows, issues) \
         VALUES ($1, 'ANNUAL', $2, $3, 'COMMITTED', $4, $5, 0, $6, 0, $7) RETURNING id",
    )
    .bind(user_id)
    .bind(file_name)
    .bind(year)
    .bind(data.rows.len() as i32)
    .bind(inserted as i32)
    .bind(skipped as i32)
    .bind(issues_json(&data.issues))
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query(
        "INSERT INTO maintenance_history (user_id, entity_type, entity_id, action, summary, after_data) \
         VALUES ($1, 'import_log', $2, 'IMPORT', $3, $4)",
    )
    .bind(user_id)
    .bind(import_log_id)
    .bind(format!(
        "Nhập kế hoạch năm {year} từ {file_name}: thêm {inserted} thiết bị, tạo {} kế hoạch với {plan_months_created} tháng",
        to_plan.len()
    ))
    .bind(json!({
        "year": year,
        "equipment_inserted": inserted,
        "equipment_skipped": skipped,
        "plans_created": to_plan.len(),
        "plan_months_created": plan_months_created,
    }))
    .execute(&mut *tx)
    .await?;

    if commit {
        tx.commit().await?;
    } else {
        tx.rollback().await?;
    }

    Ok(AnnualOutcome {
        groups_created,
        equipment_inserted: inserted,
        equipment_skipped: skipped,
        plans_created: to_plan.len(),
        plans_skipped,
        plan_months_created,
        committed: commit,
        import_log_id,
    })
}

// ---------------------------------------------------------------------------
// Lịch tuần
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct WeeklyOutcome {
    /// Số cặp (thiết bị, tuần) trong file.
    pub entries_total: usize,
    pub inserted: u64,
    pub skipped: u64,
    pub remapped_rows: usize,
    pub committed: bool,
    pub import_log_id: Uuid,
}

/// Nhập file lịch tuần. Cần nhập file kế hoạch năm trước để thiết bị đã tồn tại trong database.
pub async fn import_weekly(
    pool: &PgPool,
    weekly: &WeeklyData,
    recon: &Reconciliation,
    file_name: &str,
    user_id: Option<Uuid>,
    accept_remap: bool,
    commit: bool,
) -> Result<WeeklyOutcome, ImportError> {
    let errors = count(&weekly.issues, Severity::Error) + count(&recon.issues, Severity::Error);
    if errors > 0 {
        return Err(ImportError::Blocked(format!(
            "File còn {errors} lỗi cần xử lý trước khi nhập (xem báo cáo)"
        )));
    }

    // Các dòng có ID không khớp file kế hoạch, đang được đề xuất ghép theo tên
    let remapped: Vec<(usize, String, String)> = recon
        .matches
        .iter()
        .filter_map(|m| match &m.status {
            MatchStatus::Remapped { to_code } => {
                let row = &weekly.rows[m.row_index];
                Some((row.line, row.code.clone(), to_code.clone()))
            }
            _ => None,
        })
        .collect();
    if !remapped.is_empty() && !accept_remap {
        return Err(ImportError::Blocked(format!(
            "Có {} dòng lịch tháng có ID không khớp file kế hoạch và đang được đề xuất ghép theo tên. \
             Hãy xem lại danh sách rồi chạy lại với --accept-remap để xác nhận.",
            remapped.len()
        )));
    }

    let start_of: HashMap<u32, NaiveDate> = weekly.week_starts.iter().copied().collect();

    let mut tx = pool.begin().await?;

    let eq_rows: Vec<(Uuid, String)> =
        sqlx::query_as("SELECT id, code FROM equipment WHERE deleted_at IS NULL")
            .fetch_all(&mut *tx)
            .await?;
    let equipment_id: HashMap<String, Uuid> =
        eq_rows.into_iter().map(|(id, code)| (key(&code), id)).collect();

    let mut ids: Vec<Uuid> = Vec::new();
    let mut weeks: Vec<i16> = Vec::new();
    let mut starts: Vec<NaiveDate> = Vec::new();
    let mut forms: Vec<Option<String>> = Vec::new();

    for m in &recon.matches {
        let row = &weekly.rows[m.row_index];
        let code = match &m.status {
            MatchStatus::Exact => &row.code,
            MatchStatus::Remapped { to_code } => to_code,
            MatchStatus::Unresolved { .. } => {
                return Err(ImportError::Blocked(format!(
                    "Dòng {} ({}) chưa được ghép với thiết bị nào",
                    row.line, row.code
                )))
            }
        };
        let eid = equipment_id.get(&key(code)).copied().ok_or_else(|| {
            ImportError::Blocked(format!(
                "Thiết bị {code} chưa có trong database. Hãy nhập file kế hoạch năm trước."
            ))
        })?;
        for week in &row.weeks {
            let start = start_of.get(week).copied().ok_or_else(|| {
                ImportError::Blocked(format!("Không tính được ngày bắt đầu của tuần {week}"))
            })?;
            ids.push(eid);
            weeks.push(*week as i16);
            starts.push(start);
            forms.push(row.form.clone());
        }
    }

    // Lịch tuần có thể trùng với dữ liệu đã nhập trước đó: bỏ qua, không ghi đè
    let inserted = if ids.is_empty() {
        0
    } else {
        sqlx::query(
            "INSERT INTO maintenance_schedules (equipment_id, week_year, iso_week, week_start, form, source) \
             SELECT t.equipment_id, $2::int4, t.iso_week, t.week_start, t.form, 'IMPORT' \
             FROM UNNEST($1::uuid[], $3::int2[], $4::date[], $5::text[]) \
                 AS t(equipment_id, iso_week, week_start, form) \
             ON CONFLICT (equipment_id, week_year, iso_week) DO NOTHING",
        )
        .bind(&ids)
        .bind(weekly.year)
        .bind(&weeks)
        .bind(&starts)
        .bind(&forms)
        .execute(&mut *tx)
        .await?
        .rows_affected()
    };
    let entries_total = ids.len();
    let skipped = entries_total as u64 - inserted;

    let mut all_issues: Vec<Issue> = weekly.issues.clone();
    all_issues.extend(recon.issues.iter().cloned());

    let import_log_id: Uuid = sqlx::query_scalar(
        "INSERT INTO import_logs \
             (user_id, kind, file_name, plan_year, status, total_rows, inserted_rows, updated_rows, skipped_rows, error_rows, issues) \
         VALUES ($1, 'WEEKLY', $2, $3, 'COMMITTED', $4, $5, 0, $6, 0, $7) RETURNING id",
    )
    .bind(user_id)
    .bind(file_name)
    .bind(weekly.year)
    .bind(weekly.rows.len() as i32)
    .bind(inserted as i32)
    .bind(skipped as i32)
    .bind(issues_json(&all_issues))
    .fetch_one(&mut *tx)
    .await?;

    let remaps_json: Vec<serde_json::Value> = remapped
        .iter()
        .map(|(line, from, to)| json!({ "line": line, "csv_id": from, "mapped_to": to }))
        .collect();

    sqlx::query(
        "INSERT INTO maintenance_history (user_id, entity_type, entity_id, action, summary, after_data) \
         VALUES ($1, 'import_log', $2, 'IMPORT', $3, $4)",
    )
    .bind(user_id)
    .bind(import_log_id)
    .bind(format!(
        "Nhập lịch tuần ISO năm {} từ {file_name}: thêm {inserted} lịch, bỏ qua {skipped}; {} dòng được ghép lại theo tên",
        weekly.year,
        remapped.len()
    ))
    .bind(json!({
        "week_year": weekly.year,
        "schedule_entries_inserted": inserted,
        "schedule_entries_skipped": skipped,
        "remapped_by_name": remaps_json,
    }))
    .execute(&mut *tx)
    .await?;

    if commit {
        tx.commit().await?;
    } else {
        tx.rollback().await?;
    }

    Ok(WeeklyOutcome {
        entries_total,
        inserted,
        skipped,
        remapped_rows: remapped.len(),
        committed: commit,
        import_log_id,
    })
}