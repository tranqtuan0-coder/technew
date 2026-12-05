use leptos::prelude::*;
use serde::{Deserialize, Serialize};

use crate::api::annual::{diff_months, DeviceEdit, Edits};
use crate::api::equipment::MutationResult;

pub const DEFAULT_MONTHLY_PAGE_SIZE: i64 = 30;
#[cfg(feature = "ssr")]
const CALENDAR_LIMIT: i64 = 400;
#[cfg(feature = "ssr")]
const RECONCILE_LIMIT: i64 = 50;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MonthlyFilter {
    pub search: String,
    /// Tên nhóm; rỗng = tất cả
    pub group: String,
    /// false = chỉ thiết bị đã có lịch trong tháng; true = mọi thiết bị (để thêm lịch mới)
    pub scope_all: bool,
    /// Bắt đầu từ 1
    pub page: i64,
    pub page_size: i64,
}

impl Default for MonthlyFilter {
    fn default() -> Self {
        Self {
            search: String::new(),
            group: String::new(),
            scope_all: false,
            page: 1,
            page_size: DEFAULT_MONTHLY_PAGE_SIZE,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DayCell {
    pub day: u32,
    /// Ngày này có thuộc tháng đang xem không (tuần đầu/cuối có thể lấn sang tháng khác).
    pub in_month: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WeekDto {
    pub week: i16,
    /// Ví dụ "28/09 – 04/10"
    pub range: String,
    pub days: Vec<DayCell>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MonthlyRow {
    pub id: String,
    pub code: String,
    pub name: String,
    pub group_name: String,
    /// Các tuần (số tuần ISO) của tháng này mà thiết bị có lịch.
    pub weeks: Vec<i16>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MonthlyGrid {
    pub year: i32,
    pub month: i32,
    pub weeks: Vec<WeekDto>,
    pub items: Vec<MonthlyRow>,
    pub total: i64,
    pub page: i64,
    pub page_size: i64,
    /// Tổng số lịch tuần và số thiết bị có lịch trong tháng (bất kể bộ lọc).
    pub entries_total: i64,
    pub devices_scheduled: i64,
}

impl MonthlyGrid {
    pub fn total_pages(&self) -> i64 {
        ((self.total + self.page_size - 1) / self.page_size).max(1)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CalendarEntry {
    pub code: String,
    pub name: String,
    pub group_name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CalendarWeek {
    pub week: WeekDto,
    pub entries: Vec<CalendarEntry>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CalendarData {
    pub year: i32,
    pub month: i32,
    pub weeks: Vec<CalendarWeek>,
    /// Có nhiều lịch hơn mức hiển thị được không.
    pub truncated: bool,
}

/// Thay đổi của một thiết bị: các tuần lúc bắt đầu sửa và các tuần cuối cùng.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WeekChange {
    pub equipment_id: String,
    pub original: Vec<i16>,
    pub weeks: Vec<i16>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeviceRef {
    pub code: String,
    pub name: String,
}

/// Kết quả đối soát kế hoạch năm với lịch tuần của một tháng. Chỉ báo, không sửa dữ liệu.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MonthReconciliation {
    pub year: i32,
    pub month: i32,
    /// Năm này đã có kế hoạch năm chưa? Chưa có thì không thể đối soát.
    pub annual_exists: bool,
    /// Số thiết bị có kế hoạch năm cho tháng này.
    pub annual_in_month: i64,
    /// Số thiết bị có lịch tuần trong tháng này.
    pub weekly_in_month: i64,
    pub missing_in_weekly: i64,
    pub missing_list: Vec<DeviceRef>,
    pub extra_in_weekly: i64,
    pub extra_list: Vec<DeviceRef>,
}

// ---------------------------------------------------------------------------
// Chỉnh sửa trên trình duyệt (logic thuần, có test)
// ---------------------------------------------------------------------------

pub fn week_list(weeks: &[i16]) -> String {
    weeks.iter().map(|w| format!("Tuần {w}")).collect::<Vec<_>>().join(", ")
}

/// Mô tả một thay đổi, ví dụ "DL0001: thêm Tuần 41 · bỏ Tuần 40".
pub fn describe_week_edit(edit: &DeviceEdit) -> String {
    let (added, removed) = diff_months(&edit.original, &edit.months);
    let mut parts = Vec::new();
    if !added.is_empty() {
        parts.push(format!("thêm {}", week_list(&added)));
    }
    if !removed.is_empty() {
        parts.push(format!("bỏ {}", week_list(&removed)));
    }
    format!("{}: {}", edit.code, parts.join(" · "))
}

/// Dùng lại cấu trúc `Edits` của trang Kế hoạch năm: ở đây các "tháng" chính là số tuần.
pub fn to_week_changes(edits: &Edits) -> Vec<WeekChange> {
    let mut items: Vec<(&String, &DeviceEdit)> = edits.iter().collect();
    items.sort_by(|a, b| a.1.code.cmp(&b.1.code));
    items
        .into_iter()
        .map(|(id, e)| WeekChange {
            equipment_id: id.clone(),
            original: e.original.clone(),
            weeks: e.months.clone(),
        })
        .collect()
}

fn join_nums(values: &[i16]) -> String {
    values.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",")
}

fn parse_nums(text: &str) -> Result<Vec<i16>, String> {
    text.split(',')
        .filter(|p| !p.is_empty())
        .map(|p| p.parse::<i16>().map_err(|_| "Dữ liệu thay đổi gửi lên không hợp lệ.".to_string()))
        .collect()
}

/// Mã hóa thành chuỗi gọn `id|tuần ban đầu|tuần mới;id|...` (xem giải thích ở trang Kế hoạch năm).
pub fn encode_week_changes(changes: &[WeekChange]) -> String {
    changes
        .iter()
        .map(|c| format!("{}|{}|{}", c.equipment_id, join_nums(&c.original), join_nums(&c.weeks)))
        .collect::<Vec<_>>()
        .join(";")
}

pub fn decode_week_changes(text: &str) -> Result<Vec<WeekChange>, String> {
    let bad = || "Dữ liệu thay đổi gửi lên không hợp lệ.".to_string();
    let mut out = Vec::new();
    for part in text.split(';').filter(|p| !p.is_empty()) {
        let fields: Vec<&str> = part.split('|').collect();
        if fields.len() != 3 {
            return Err(bad());
        }
        out.push(WeekChange {
            equipment_id: fields[0].to_string(),
            original: parse_nums(fields[1])?,
            weeks: parse_nums(fields[2])?,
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

/// Kiểm tra năm/tháng và trả về các tuần ISO của tháng đó.
#[cfg(feature = "ssr")]
fn month_weeks(year: i32, month: i32) -> Result<Vec<crate::server::weeks::WeekInfo>, ServerFnError> {
    if !(2000..=2100).contains(&year) || !(1..=12).contains(&month) {
        return Err(ServerFnError::new("Năm hoặc tháng không hợp lệ"));
    }
    Ok(crate::server::weeks::weeks_of_month(year, month as u32))
}

#[cfg(feature = "ssr")]
pub(crate) fn push_search_group(qb: &mut sqlx::QueryBuilder<'_, sqlx::Postgres>, search: &str, group: &str) {
    let search = crate::server::import::text::clean(search);
    if !search.is_empty() {
        let pattern = format!("%{}%", crate::api::equipment::escape_like(&search));
        qb.push(" AND (e.code ILIKE ").push_bind(pattern.clone());
        qb.push(" OR e.name ILIKE ").push_bind(pattern.clone());
        qb.push(" OR coalesce(e.location, '') ILIKE ").push_bind(pattern);
        qb.push(")");
    }
    if !group.is_empty() {
        qb.push(" AND g.name = ").push_bind(group.to_string());
    }
}

#[cfg(feature = "ssr")]
fn push_monthly_filters(
    qb: &mut sqlx::QueryBuilder<'_, sqlx::Postgres>,
    f: &MonthlyFilter,
    year: i32,
    week_nums: &[i16],
) {
    qb.push(" WHERE e.deleted_at IS NULL");
    push_search_group(qb, &f.search, &f.group);
    if !f.scope_all {
        qb.push(" AND EXISTS (SELECT 1 FROM maintenance_schedules x WHERE x.equipment_id = e.id AND x.week_year = ")
            .push_bind(year);
        qb.push(" AND x.iso_week = ANY(").push_bind(week_nums.to_vec()).push("))");
    }
}

/// Tháng hiện tại theo giờ Việt Nam (do database tính).
#[server]
pub async fn current_month() -> Result<i32, ServerFnError> {
    use crate::api::auth::require_user;
    use crate::server::db;

    require_user().await?;
    sqlx::query_scalar("SELECT EXTRACT(MONTH FROM (now() AT TIME ZONE 'Asia/Ho_Chi_Minh'))::int4")
        .fetch_one(db::pool())
        .await
        .map_err(db_error)
}

/// Lưới lịch tuần của một tháng: mỗi thiết bị một dòng kèm các tuần có lịch. Mọi vai trò đều được xem.
#[server]
pub async fn list_monthly_grid(
    year: i32,
    month: i32,
    filter: MonthlyFilter,
) -> Result<MonthlyGrid, ServerFnError> {
    use sqlx::types::Uuid;
    use sqlx::{Postgres, QueryBuilder};

    use crate::api::auth::require_user;
    use crate::server::{db, weeks};

    require_user().await?;
    let info = month_weeks(year, month)?;
    let week_nums: Vec<i16> = info.iter().map(|w| w.week).collect();
    let pool = db::pool();
    let page_size = filter.page_size.clamp(10, 100);

    let mut count_qb = QueryBuilder::<Postgres>::new(
        "SELECT count(*) FROM equipment e JOIN equipment_groups g ON g.id = e.group_id",
    );
    push_monthly_filters(&mut count_qb, &filter, year, &week_nums);
    let total: i64 = count_qb
        .build_query_scalar()
        .fetch_one(pool)
        .await
        .map_err(db_error)?;

    let total_pages = ((total + page_size - 1) / page_size).max(1);
    let page = filter.page.clamp(1, total_pages);

    let mut qb = QueryBuilder::<Postgres>::new(
        "SELECT e.id, e.code, e.name, g.name, \
                coalesce(array_agg(s.iso_week ORDER BY s.iso_week) FILTER (WHERE s.id IS NOT NULL), ARRAY[]::int2[]) \
         FROM equipment e \
         JOIN equipment_groups g ON g.id = e.group_id \
         LEFT JOIN maintenance_schedules s ON s.equipment_id = e.id AND s.week_year = ",
    );
    qb.push_bind(year);
    qb.push(" AND s.iso_week = ANY(").push_bind(week_nums.clone()).push(")");
    push_monthly_filters(&mut qb, &filter, year, &week_nums);
    qb.push(" GROUP BY e.id, e.code, e.name, g.name ORDER BY e.code LIMIT ")
        .push_bind(page_size);
    qb.push(" OFFSET ").push_bind((page - 1) * page_size);

    type Row = (Uuid, String, String, String, Vec<i16>);
    let rows: Vec<Row> = qb
        .build_query_as::<Row>()
        .fetch_all(pool)
        .await
        .map_err(db_error)?;
    let items = rows
        .into_iter()
        .map(|(id, code, name, group_name, weeks)| MonthlyRow {
            id: id.to_string(),
            code,
            name,
            group_name,
            weeks,
        })
        .collect();

    let (devices_scheduled, entries_total): (i64, i64) = sqlx::query_as(
        "SELECT count(DISTINCT s.equipment_id), count(*) \
         FROM maintenance_schedules s \
         JOIN equipment e ON e.id = s.equipment_id AND e.deleted_at IS NULL \
         WHERE s.week_year = $1 AND s.iso_week = ANY($2)",
    )
    .bind(year)
    .bind(&week_nums)
    .fetch_one(pool)
    .await
    .map_err(db_error)?;

    Ok(MonthlyGrid {
        year,
        month,
        weeks: info.iter().map(|w| weeks::week_dto(w, month as u32)).collect(),
        items,
        total,
        page,
        page_size,
        entries_total,
        devices_scheduled,
    })
}

/// Lịch tháng dạng "lịch": mỗi tuần một thẻ, liệt kê các thiết bị có lịch trong tuần đó.
#[server]
pub async fn month_calendar(
    year: i32,
    month: i32,
    search: String,
    group: String,
) -> Result<CalendarData, ServerFnError> {
    use sqlx::{Postgres, QueryBuilder};

    use crate::api::auth::require_user;
    use crate::server::{db, weeks};

    require_user().await?;
    let info = month_weeks(year, month)?;
    let week_nums: Vec<i16> = info.iter().map(|w| w.week).collect();
    let pool = db::pool();

    let mut qb = QueryBuilder::<Postgres>::new(
        "SELECT s.iso_week, e.code, e.name, g.name \
         FROM maintenance_schedules s \
         JOIN equipment e ON e.id = s.equipment_id AND e.deleted_at IS NULL \
         JOIN equipment_groups g ON g.id = e.group_id \
         WHERE s.week_year = ",
    );
    qb.push_bind(year);
    qb.push(" AND s.iso_week = ANY(").push_bind(week_nums).push(")");
    push_search_group(&mut qb, &search, &group);
    qb.push(" ORDER BY s.iso_week, e.code LIMIT ").push_bind(CALENDAR_LIMIT + 1);

    let mut rows: Vec<(i16, String, String, String)> = qb
        .build_query_as::<(i16, String, String, String)>()
        .fetch_all(pool)
        .await
        .map_err(db_error)?;
    let truncated = rows.len() as i64 > CALENDAR_LIMIT;
    rows.truncate(CALENDAR_LIMIT as usize);

    let weeks_out = info
        .iter()
        .map(|w| CalendarWeek {
            week: weeks::week_dto(w, month as u32),
            entries: rows
                .iter()
                .filter(|(week, _, _, _)| *week == w.week)
                .map(|(_, code, name, group_name)| CalendarEntry {
                    code: code.clone(),
                    name: name.clone(),
                    group_name: group_name.clone(),
                })
                .collect(),
        })
        .collect();

    Ok(CalendarData { year, month, weeks: weeks_out, truncated })
}

/// Lưu thay đổi lịch tuần của một tháng. Chỉ Editor và Admin. Tất cả hoặc không gì cả.
#[server]
pub async fn save_monthly_schedule(
    year: i32,
    month: i32,
    changes: String,
) -> Result<MutationResult, ServerFnError> {
    use crate::api::auth::require_editor;
    use crate::server::db;
    use crate::server::equipment::ServiceError;
    use crate::server::monthly as service;

    let Ok(user) = require_editor().await else {
        return Ok(MutationResult::failure(DENIED));
    };
    let changes = match decode_week_changes(&changes) {
        Ok(c) => c,
        Err(m) => return Ok(MutationResult::failure(m)),
    };
    match service::save(db::pool(), user.id, year, month, &changes).await {
        Ok(o) => Ok(MutationResult {
            ok: true,
            message: format!(
                "Đã lưu lịch tuần tháng {month}/{year}: {} thiết bị (thêm {}, bỏ {} lịch)",
                o.devices, o.added, o.removed
            ),
            code: String::new(),
        }),
        Err(ServiceError::Db(e)) => Err(db_error(e)),
        Err(e) => Ok(MutationResult::failure(e.to_string())),
    }
}

/// Đối soát kế hoạch năm với lịch tuần của tháng đã chọn (cùng một năm). Chỉ báo, không sửa gì.
#[server]
pub async fn reconcile_month(year: i32, month: i32) -> Result<MonthReconciliation, ServerFnError> {
    use crate::api::auth::require_user;
    use crate::server::db;

    require_user().await?;
    let info = month_weeks(year, month)?;
    let week_nums: Vec<i16> = info.iter().map(|w| w.week).collect();
    let pool = db::pool();
    let month_i16 = month as i16;

    let (annual_exists, annual_in_month, weekly_in_month): (bool, i64, i64) = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM maintenance_plans WHERE year = $1::int4), \
                (SELECT count(*) FROM maintenance_plans p \
                   JOIN plan_months m ON m.plan_id = p.id AND m.month = $2::int2 \
                   JOIN equipment e ON e.id = p.equipment_id AND e.deleted_at IS NULL \
                  WHERE p.year = $1::int4), \
                (SELECT count(DISTINCT s.equipment_id) FROM maintenance_schedules s \
                   JOIN equipment e ON e.id = s.equipment_id AND e.deleted_at IS NULL \
                  WHERE s.week_year = $1::int4 AND s.iso_week = ANY($3::int2[]))",
    )
    .bind(year)
    .bind(month_i16)
    .bind(&week_nums)
    .fetch_one(pool)
    .await
    .map_err(db_error)?;

    let mut missing: Vec<(String, String, i64)> = Vec::new();
    let mut extra: Vec<(String, String, i64)> = Vec::new();
    // Chỉ so sánh khi cả hai nguồn đều có dữ liệu cho tháng này
    if annual_exists && weekly_in_month > 0 {
        missing = sqlx::query_as(
            "SELECT e.code, e.name, count(*) OVER () \
             FROM maintenance_plans p \
             JOIN plan_months m ON m.plan_id = p.id AND m.month = $2::int2 \
             JOIN equipment e ON e.id = p.equipment_id AND e.deleted_at IS NULL \
             WHERE p.year = $1::int4 \
               AND NOT EXISTS (SELECT 1 FROM maintenance_schedules s \
                               WHERE s.equipment_id = e.id AND s.week_year = $1::int4 \
                                 AND s.iso_week = ANY($3::int2[])) \
             ORDER BY e.code LIMIT 50",
        )
        .bind(year)
        .bind(month_i16)
        .bind(&week_nums)
        .fetch_all(pool)
        .await
        .map_err(db_error)?;

        extra = sqlx::query_as(
            "SELECT e.code, e.name, count(*) OVER () \
             FROM equipment e \
             WHERE e.deleted_at IS NULL \
               AND EXISTS (SELECT 1 FROM maintenance_schedules s \
                           WHERE s.equipment_id = e.id AND s.week_year = $1::int4 \
                             AND s.iso_week = ANY($3::int2[])) \
               AND NOT EXISTS (SELECT 1 FROM maintenance_plans p \
                               JOIN plan_months m ON m.plan_id = p.id \
                               WHERE p.equipment_id = e.id AND p.year = $1::int4 AND m.month = $2::int2) \
             ORDER BY e.code LIMIT 50",
        )
        .bind(year)
        .bind(month_i16)
        .bind(&week_nums)
        .fetch_all(pool)
        .await
        .map_err(db_error)?;
    }

    let missing_total = missing.first().map(|r| r.2).unwrap_or(0);
    let extra_total = extra.first().map(|r| r.2).unwrap_or(0);
    let to_refs = |rows: Vec<(String, String, i64)>| -> Vec<DeviceRef> {
        rows.into_iter()
            .take(RECONCILE_LIMIT as usize)
            .map(|(code, name, _)| DeviceRef { code, name })
            .collect()
    };

    Ok(MonthReconciliation {
        year,
        month,
        annual_exists,
        annual_in_month,
        weekly_in_month,
        missing_in_weekly: missing_total,
        missing_list: to_refs(missing),
        extra_in_weekly: extra_total,
        extra_list: to_refs(extra),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(code: &str, original: &[i16], weeks: &[i16]) -> DeviceEdit {
        DeviceEdit {
            code: code.to_string(),
            version: 0,
            original: original.to_vec(),
            months: weeks.to_vec(),
        }
    }

    #[test]
    fn describes_week_edits() {
        assert_eq!(
            describe_week_edit(&edit("DL0001", &[40], &[41])),
            "DL0001: thêm Tuần 41 · bỏ Tuần 40"
        );
        assert_eq!(describe_week_edit(&edit("A1", &[], &[42, 43])), "A1: thêm Tuần 42, Tuần 43");
        assert_eq!(week_list(&[44]), "Tuần 44");
    }

    #[test]
    fn week_changes_survive_encoding() {
        let changes = vec![
            WeekChange { equipment_id: "id-1".into(), original: vec![40], weeks: vec![41, 42] },
            WeekChange { equipment_id: "id-2".into(), original: vec![], weeks: vec![] },
        ];
        let text = encode_week_changes(&changes);
        assert_eq!(text, "id-1|40|41,42;id-2||");
        assert_eq!(decode_week_changes(&text).unwrap(), changes);

        assert!(decode_week_changes("id|40").is_err()); // thiếu trường
        assert!(decode_week_changes("id|4x|41").is_err()); // không phải số
        assert!(decode_week_changes("id|1|2|3").is_err()); // thừa trường
        assert_eq!(decode_week_changes("").unwrap(), vec![]);
    }

    #[test]
    fn grid_pages() {
        let grid = MonthlyGrid {
            year: 2026,
            month: 10,
            weeks: vec![],
            items: vec![],
            total: 40,
            page: 1,
            page_size: 30,
            entries_total: 40,
            devices_scheduled: 40,
        };
        assert_eq!(grid.total_pages(), 2);
    }
}