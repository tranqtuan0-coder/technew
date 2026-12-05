use leptos::prelude::*;
use serde::{Deserialize, Serialize};

use crate::api::equipment::MutationResult;

pub const DEFAULT_EXEC_PAGE_SIZE: i64 = 50;

/// Các trạng thái hiển thị (đã tính cả "chưa cập nhật" và "quá hạn"), theo thứ tự hiện trên bộ lọc.
pub const STATUS_FILTERS: [&str; 6] = [
    "UNRECORDED",
    "PLANNED",
    "IN_PROGRESS",
    "OVERDUE",
    "COMPLETED",
    "CANCELLED",
];

pub fn status_label(code: &str) -> &'static str {
    match code {
        "UNRECORDED" => "Chưa cập nhật",
        "PLANNED" => "Đã lên kế hoạch",
        "IN_PROGRESS" => "Đang thực hiện",
        "OVERDUE" => "Quá hạn",
        "COMPLETED" => "Hoàn thành",
        "CANCELLED" => "Đã hủy",
        _ => "Không rõ",
    }
}

/// Viết trọn chuỗi class để Tailwind nhận ra.
pub fn status_badge_class(code: &str) -> &'static str {
    match code {
        "UNRECORDED" => "inline-flex items-center whitespace-nowrap rounded-full bg-slate-400/15 px-2.5 py-1 text-xs font-medium text-slate-300",
        "PLANNED" => "inline-flex items-center whitespace-nowrap rounded-full bg-blue-400/15 px-2.5 py-1 text-xs font-medium text-blue-300",
        "IN_PROGRESS" => "inline-flex items-center whitespace-nowrap rounded-full bg-amber-400/15 px-2.5 py-1 text-xs font-medium text-amber-300",
        "OVERDUE" => "inline-flex items-center whitespace-nowrap rounded-full bg-rose-400/15 px-2.5 py-1 text-xs font-medium text-rose-300",
        "COMPLETED" => "inline-flex items-center whitespace-nowrap rounded-full bg-emerald-400/15 px-2.5 py-1 text-xs font-medium text-emerald-300",
        _ => "inline-flex items-center whitespace-nowrap rounded-full bg-slate-500/15 px-2.5 py-1 text-xs font-medium text-slate-400",
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExecutionFilter {
    /// 0 = cả năm; 1..=12 = một tháng (theo tuần ISO, tính theo ngày thứ Năm)
    pub month: i32,
    /// Trạng thái hiển thị; rỗng = tất cả
    pub status: String,
    pub group: String,
    pub search: String,
    /// Bắt đầu từ 1
    pub page: i64,
    pub page_size: i64,
}

impl Default for ExecutionFilter {
    fn default() -> Self {
        Self {
            month: 0,
            status: String::new(),
            group: String::new(),
            search: String::new(),
            page: 1,
            page_size: DEFAULT_EXEC_PAGE_SIZE,
        }
    }
}

/// Một lịch tuần kèm kết quả thực hiện (nếu có). Chuỗi rỗng nghĩa là "không có".
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExecutionItem {
    pub schedule_id: String,
    pub code: String,
    pub name: String,
    pub group_name: String,
    /// Ví dụ "Tuần 40/2026"
    pub week_label: String,
    /// Ví dụ "28/09 – 04/10"
    pub week_range: String,
    pub due_label: String,
    pub due_iso: String,
    /// Trạng thái hiển thị (xem `STATUS_FILTERS`)
    pub status: String,
    /// Trạng thái đã lưu (PLANNED, IN_PROGRESS, COMPLETED, CANCELLED); rỗng nếu chưa có bản ghi
    pub raw_status: String,
    pub actual_iso: String,
    pub actual_label: String,
    pub assignee_id: String,
    pub assignee_name: String,
    pub note: String,
    /// Phiên bản bản ghi thực hiện (0 nếu chưa có), để phát hiện có người khác vừa sửa.
    pub version: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StatusCount {
    pub status: String,
    pub count: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExecutionRows {
    pub year: i32,
    pub items: Vec<ExecutionItem>,
    /// Tổng số dòng theo bộ lọc (kể cả bộ lọc trạng thái).
    pub total: i64,
    pub page: i64,
    pub page_size: i64,
    /// Số lượng theo từng trạng thái (không áp dụng bộ lọc trạng thái, để hiện trên các nút lọc).
    pub counts: Vec<StatusCount>,
    /// Ngày hôm nay theo giờ Việt Nam, dạng YYYY-MM-DD.
    pub today: String,
}

impl ExecutionRows {
    pub fn total_pages(&self) -> i64 {
        ((self.total + self.page_size - 1) / self.page_size).max(1)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AssigneeOption {
    pub id: String,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BulkItem {
    pub schedule_id: String,
    pub version: i64,
}

/// Mã hóa thành chuỗi gọn `id|phiên bản;id|phiên bản` (lý do dùng chuỗi: xem trang Kế hoạch năm).
pub fn encode_bulk_items(items: &[BulkItem]) -> String {
    items
        .iter()
        .map(|i| format!("{}|{}", i.schedule_id, i.version))
        .collect::<Vec<_>>()
        .join(";")
}

pub fn decode_bulk_items(text: &str) -> Result<Vec<BulkItem>, String> {
    let bad = || "Dữ liệu gửi lên không hợp lệ.".to_string();
    let mut out = Vec::new();
    for part in text.split(';').filter(|p| !p.is_empty()) {
        let (id, version) = part.split_once('|').ok_or_else(bad)?;
        out.push(BulkItem {
            schedule_id: id.to_string(),
            version: version.parse::<i64>().map_err(|_| bad())?,
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Chỉ chạy phía server
// ---------------------------------------------------------------------------

#[cfg(feature = "ssr")]
fn db_error(e: sqlx::Error) -> ServerFnError {
    eprintln!("Lỗi database: {e}");
    ServerFnError::new("Lỗi hệ thống, vui lòng thử lại sau.")
}

#[cfg(feature = "ssr")]
const DENIED: &str = "Bạn không có quyền thực hiện thao tác này, hoặc phiên đăng nhập đã hết hạn.";

/// Câu truy vấn gốc: mỗi lịch tuần một dòng, kèm kết quả thực hiện và trạng thái hiển thị.
/// Phải khớp với `due_date` trong server/execution.rs (Chủ nhật cuối tuần, tối đa 31/12 của năm ISO).
#[cfg(feature = "ssr")]
pub(crate) fn push_exec_inner(
    qb: &mut sqlx::QueryBuilder<'_, sqlx::Postgres>,
    year: i32,
    weeks: Option<&[i16]>,
    search: &str,
    group: &str,
) {
    qb.push(
        "SELECT s.id AS schedule_id, e.code, e.name, g.name AS group_name, \
                s.week_year, s.iso_week, s.week_start, \
                LEAST(s.week_start + 6, make_date(s.week_year, 12, 31)) AS due_date, \
                x.status AS exec_status, x.actual_date, x.assignee_id, \
                u.full_name AS assignee_name, x.note, \
                coalesce((extract(epoch from x.updated_at) * 1000000)::bigint, 0) AS version, \
                CASE \
                  WHEN x.id IS NULL THEN \
                    CASE WHEN LEAST(s.week_start + 6, make_date(s.week_year, 12, 31)) < td.d \
                         THEN 'UNRECORDED' ELSE 'PLANNED' END \
                  WHEN x.status IN ('PLANNED', 'IN_PROGRESS') AND x.planned_date < td.d THEN 'OVERDUE' \
                  ELSE x.status \
                END AS display_status \
         FROM maintenance_schedules s \
         JOIN equipment e ON e.id = s.equipment_id AND e.deleted_at IS NULL \
         JOIN equipment_groups g ON g.id = e.group_id \
         LEFT JOIN maintenance_executions x ON x.schedule_id = s.id \
         LEFT JOIN users u ON u.id = x.assignee_id \
         CROSS JOIN (SELECT (now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date AS d) td \
         WHERE s.week_year = ",
    );
    qb.push_bind(year);
    if let Some(w) = weeks {
        qb.push(" AND s.iso_week = ANY(").push_bind(w.to_vec()).push(")");
    }
    crate::api::monthly::push_search_group(qb, search, group);
}

/// Danh sách lịch tuần kèm trạng thái thực hiện. Mọi vai trò đã đăng nhập đều được xem.
#[server]
pub async fn list_executions(year: i32, filter: ExecutionFilter) -> Result<ExecutionRows, ServerFnError> {
    use chrono::{Duration, NaiveDate};
    use sqlx::types::Uuid;
    use sqlx::{Postgres, QueryBuilder};

    use crate::api::auth::require_user;
    use crate::server::{db, weeks};

    require_user().await?;
    if !(2000..=2100).contains(&year) || !(0..=12).contains(&filter.month) {
        return Err(ServerFnError::new("Năm hoặc tháng không hợp lệ"));
    }
    if !filter.status.is_empty() && !STATUS_FILTERS.contains(&filter.status.as_str()) {
        return Err(ServerFnError::new("Trạng thái không hợp lệ"));
    }
    let pool = db::pool();
    let page_size = filter.page_size.clamp(10, 100);

    let week_nums: Option<Vec<i16>> = if filter.month > 0 {
        Some(
            weeks::weeks_of_month(year, filter.month as u32)
                .iter()
                .map(|w| w.week)
                .collect(),
        )
    } else {
        None
    };

    let today: NaiveDate = sqlx::query_scalar("SELECT (now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date")
        .fetch_one(pool)
        .await
        .map_err(db_error)?;

    // Số lượng theo từng trạng thái (không áp dụng bộ lọc trạng thái)
    let mut cnt_qb =
        QueryBuilder::<Postgres>::new("SELECT t.display_status, count(*) FROM (");
    push_exec_inner(&mut cnt_qb, year, week_nums.as_deref(), &filter.search, &filter.group);
    cnt_qb.push(") t GROUP BY t.display_status");
    let count_rows: Vec<(String, i64)> = cnt_qb
        .build_query_as::<(String, i64)>()
        .fetch_all(pool)
        .await
        .map_err(db_error)?;
    let counts: Vec<StatusCount> = count_rows
        .into_iter()
        .map(|(status, count)| StatusCount { status, count })
        .collect();

    // Tổng số dòng theo bộ lọc (kể cả trạng thái)
    let total: i64 = if filter.status.is_empty() {
        counts.iter().map(|c| c.count).sum()
    } else {
        counts
            .iter()
            .find(|c| c.status == filter.status)
            .map(|c| c.count)
            .unwrap_or(0)
    };

    let total_pages = ((total + page_size - 1) / page_size).max(1);
    let page = filter.page.clamp(1, total_pages);

    let mut qb = QueryBuilder::<Postgres>::new(
        "SELECT t.schedule_id, t.code, t.name, t.group_name, t.week_year, t.iso_week, t.week_start, \
                t.due_date, t.display_status, t.exec_status, t.actual_date, t.assignee_id, \
                t.assignee_name, t.note, t.version \
         FROM (",
    );
    push_exec_inner(&mut qb, year, week_nums.as_deref(), &filter.search, &filter.group);
    qb.push(") t");
    if !filter.status.is_empty() {
        qb.push(" WHERE t.display_status = ").push_bind(filter.status.clone());
    }
    qb.push(" ORDER BY t.due_date, t.code LIMIT ").push_bind(page_size);
    qb.push(" OFFSET ").push_bind((page - 1) * page_size);

    type Row = (
        Uuid,
        String,
        String,
        String,
        i32,
        i16,
        NaiveDate,
        NaiveDate,
        String,
        Option<String>,
        Option<NaiveDate>,
        Option<Uuid>,
        Option<String>,
        Option<String>,
        i64,
    );
    let rows: Vec<Row> = qb
        .build_query_as::<Row>()
        .fetch_all(pool)
        .await
        .map_err(db_error)?;

    let items = rows
        .into_iter()
        .map(
            |(
                schedule_id,
                code,
                name,
                group_name,
                week_year,
                iso_week,
                week_start,
                due,
                status,
                raw_status,
                actual,
                assignee_id,
                assignee_name,
                note,
                version,
            )| {
                let week_end = week_start.checked_add_signed(Duration::days(6)).unwrap_or(week_start);
                ExecutionItem {
                    schedule_id: schedule_id.to_string(),
                    code,
                    name,
                    group_name,
                    week_label: format!("Tuần {iso_week}/{week_year}"),
                    week_range: format!("{} – {}", week_start.format("%d/%m"), week_end.format("%d/%m")),
                    due_label: due.format("%d/%m/%Y").to_string(),
                    due_iso: due.format("%Y-%m-%d").to_string(),
                    status,
                    raw_status: raw_status.unwrap_or_default(),
                    actual_iso: actual.map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default(),
                    actual_label: actual.map(|d| d.format("%d/%m/%Y").to_string()).unwrap_or_default(),
                    assignee_id: assignee_id.map(|u| u.to_string()).unwrap_or_default(),
                    assignee_name: assignee_name.unwrap_or_default(),
                    note: note.unwrap_or_default(),
                    version,
                }
            },
        )
        .collect();

    Ok(ExecutionRows {
        year,
        items,
        total,
        page,
        page_size,
        counts,
        today: today.format("%Y-%m-%d").to_string(),
    })
}

/// Danh sách người có thể được phân công (tài khoản đang hoạt động). Chỉ Editor và Admin.
#[server]
pub async fn list_assignees() -> Result<Vec<AssigneeOption>, ServerFnError> {
    use sqlx::types::Uuid;

    use crate::api::auth::require_editor;
    use crate::server::db;

    require_editor().await?;
    let rows: Vec<(Uuid, String, String)> =
        sqlx::query_as("SELECT id, full_name, username FROM users WHERE is_active ORDER BY full_name")
            .fetch_all(db::pool())
            .await
            .map_err(db_error)?;
    Ok(rows
        .into_iter()
        .map(|(id, full_name, username)| AssigneeOption {
            id: id.to_string(),
            label: format!("{full_name} ({username})"),
        })
        .collect())
}

/// Cập nhật kết quả của một lịch tuần. Chỉ Editor và Admin.
#[server]
pub async fn save_execution(
    schedule_id: String,
    version: i64,
    status: String,
    actual_date: String,
    assignee_id: String,
    note: String,
) -> Result<MutationResult, ServerFnError> {
    use sqlx::types::Uuid;

    use crate::api::auth::require_editor;
    use crate::server::db;
    use crate::server::equipment::ServiceError;
    use crate::server::execution as service;

    let Ok(user) = require_editor().await else {
        return Ok(MutationResult::failure(DENIED));
    };
    let Ok(schedule_id) = schedule_id.parse::<Uuid>() else {
        return Ok(MutationResult::failure("Mã lịch không hợp lệ."));
    };
    let pool = db::pool();
    let today = service::today(pool).await.map_err(db_error)?;
    let input = match service::validate_input(&status, &actual_date, &assignee_id, &note, today) {
        Ok(i) => i,
        Err(m) => return Ok(MutationResult::failure(m)),
    };
    match service::save_one(pool, user.id, schedule_id, version, &input).await {
        Ok(message) => Ok(MutationResult { ok: true, message, code: String::new() }),
        Err(ServiceError::Db(e)) => Err(db_error(e)),
        Err(e) => Ok(MutationResult::failure(e.to_string())),
    }
}

/// Cập nhật kết quả của nhiều lịch tuần cùng lúc. Chỉ Editor và Admin. Tất cả hoặc không gì cả.
/// `items` là chuỗi do `encode_bulk_items` tạo ra; `date_mode` là "due" hoặc "fixed".
#[server]
pub async fn bulk_update_execution(
    items: String,
    status: String,
    date_mode: String,
    fixed_date: String,
    assignee_id: String,
    note: String,
) -> Result<MutationResult, ServerFnError> {
    use crate::api::auth::require_editor;
    use crate::server::db;
    use crate::server::equipment::ServiceError;
    use crate::server::execution as service;

    let Ok(user) = require_editor().await else {
        return Ok(MutationResult::failure(DENIED));
    };
    let items = match decode_bulk_items(&items) {
        Ok(i) => i,
        Err(m) => return Ok(MutationResult::failure(m)),
    };
    let pool = db::pool();
    let today = service::today(pool).await.map_err(db_error)?;
    let params = match service::validate_bulk(&status, &date_mode, &fixed_date, &assignee_id, &note, today) {
        Ok(p) => p,
        Err(m) => return Ok(MutationResult::failure(m)),
    };
    match service::bulk(pool, user.id, &items, &params, today).await {
        Ok(o) => Ok(MutationResult {
            ok: true,
            message: format!(
                "Đã cập nhật {} lịch thành \"{}\"{}",
                o.updated,
                crate::api::execution::status_label(&params.status),
                if o.skipped > 0 {
                    format!(" ({} lịch đã ở trạng thái này nên được bỏ qua)", o.skipped)
                } else {
                    String::new()
                }
            ),
            code: String::new(),
        }),
        Err(ServiceError::Db(e)) => Err(db_error(e)),
        Err(e) => Ok(MutationResult::failure(e.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_status_has_label_and_distinct_badge() {
        let mut badges = std::collections::HashSet::new();
        for code in STATUS_FILTERS {
            assert_ne!(status_label(code), "Không rõ", "{code}");
            badges.insert(status_badge_class(code));
        }
        assert_eq!(badges.len(), STATUS_FILTERS.len());
        assert_eq!(status_label("OVERDUE"), "Quá hạn");
        assert_eq!(status_label("UNRECORDED"), "Chưa cập nhật");
    }

    #[test]
    fn bulk_items_survive_encoding() {
        let items = vec![
            BulkItem { schedule_id: "id-1".into(), version: 0 },
            BulkItem { schedule_id: "id-2".into(), version: 1_700_000_000_000_000 },
        ];
        let text = encode_bulk_items(&items);
        assert_eq!(text, "id-1|0;id-2|1700000000000000");
        assert_eq!(decode_bulk_items(&text).unwrap(), items);

        assert!(decode_bulk_items("id-1").is_err()); // thiếu phiên bản
        assert!(decode_bulk_items("id-1|abc").is_err()); // phiên bản không phải số
        assert_eq!(decode_bulk_items("").unwrap(), vec![]);
    }

    #[test]
    fn page_count() {
        let rows = ExecutionRows {
            year: 2026,
            items: vec![],
            total: 40,
            page: 1,
            page_size: 50,
            counts: vec![],
            today: String::new(),
        };
        assert_eq!(rows.total_pages(), 1);
    }
}