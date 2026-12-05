use leptos::prelude::*;
use serde::{Deserialize, Serialize};

pub const DEFAULT_PAGE_SIZE: i64 = 25;

/// Bộ lọc, sắp xếp và phân trang của danh sách thiết bị.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EquipmentFilter {
    pub search: String,
    /// Tên nhóm; rỗng = tất cả
    pub group: String,
    pub location: String,
    pub frequency: String,
    /// "code" | "name" | "group" | "location" | "frequency"
    pub sort: String,
    pub desc: bool,
    /// Bắt đầu từ 1
    pub page: i64,
    pub page_size: i64,
}

impl Default for EquipmentFilter {
    fn default() -> Self {
        Self {
            search: String::new(),
            group: String::new(),
            location: String::new(),
            frequency: String::new(),
            sort: "code".to_string(),
            desc: false,
            page: 1,
            page_size: DEFAULT_PAGE_SIZE,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EquipmentItem {
    pub id: String,
    pub code: String,
    pub name: String,
    pub group_name: String,
    pub location: Option<String>,
    pub model_code: Option<String>,
    pub frequency_label: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EquipmentRows {
    pub items: Vec<EquipmentItem>,
    pub total: i64,
    pub page: i64,
    pub page_size: i64,
}

impl EquipmentRows {
    pub fn total_pages(&self) -> i64 {
        ((self.total + self.page_size - 1) / self.page_size).max(1)
    }

    /// Thứ tự (từ, đến) của các dòng đang hiển thị; (0, 0) nếu rỗng.
    pub fn range(&self) -> (i64, i64) {
        if self.items.is_empty() {
            (0, 0)
        } else {
            let first = (self.page - 1) * self.page_size + 1;
            (first, first + self.items.len() as i64 - 1)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FilterOptions {
    pub groups: Vec<String>,
    pub locations: Vec<String>,
    pub frequencies: Vec<String>,
}

/// Dữ liệu người dùng nhập khi thêm hoặc sửa thiết bị. Chuỗi rỗng = không có (với các trường tùy chọn).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct EquipmentInput {
    pub code: String,
    pub name: String,
    pub group: String,
    pub location: String,
    pub model_code: String,
    pub frequency_label: String,
}

/// Kết quả của thao tác ghi. Lỗi nghiệp vụ (trùng mã, thiếu quyền...) là `ok = false`,
/// chỉ lỗi hệ thống mới là `Err`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MutationResult {
    pub ok: bool,
    pub message: String,
    pub code: String,
}

impl MutationResult {
    pub fn failure(message: impl Into<String>) -> Self {
        Self { ok: false, message: message.into(), code: String::new() }
    }
}

/// Kế hoạch năm của một thiết bị: các tháng có bảo trì (1..=12).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlanYear {
    pub year: i32,
    pub source: String,
    pub months: Vec<i16>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WeekEntry {
    /// Ví dụ: "Tuần 40/2026 · 28/09 – 04/10/2026"
    pub label: String,
    pub source: String,
    pub form: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub action: String,
    pub summary: Option<String>,
    pub when: String,
    pub who: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EquipmentDetail {
    pub id: String,
    /// Phiên bản bản ghi (để phát hiện có người khác vừa sửa).
    pub version: i64,
    pub code: String,
    pub name: String,
    pub group_name: String,
    pub location: Option<String>,
    pub model_code: Option<String>,
    pub type_label: Option<String>,
    pub frequency_label: String,
    pub plans: Vec<PlanYear>,
    pub weeks: Vec<WeekEntry>,
    pub history: Vec<HistoryEntry>,
}

/// Nguồn của một dòng kế hoạch/lịch, viết bằng tiếng Việt.
pub fn source_label(source: &str) -> &'static str {
    match source {
        "IMPORT" => "Nhập từ CSV",
        "MANUAL" => "Nhập tay",
        "COPIED" => "Sao chép từ năm trước",
        "FROM_ANNUAL" => "Sinh từ kế hoạch năm",
        _ => "Không rõ nguồn",
    }
}

impl EquipmentRows {
    #[doc(hidden)]
    pub const fn empty_page_size() -> i64 {
        DEFAULT_PAGE_SIZE
    }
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

/// Escape ký tự đặc biệt của ILIKE để chuỗi người dùng gõ được hiểu theo nghĩa đen.
#[cfg(feature = "ssr")]
pub(crate) fn escape_like(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(c, '\\' | '%' | '_') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Cột sắp xếp chỉ lấy từ danh sách cố định này, không bao giờ ghép từ dữ liệu người dùng.
#[cfg(feature = "ssr")]
pub fn sort_column(key: &str) -> &'static str {
    match key {
        "name" => "lower(e.name)",
        "group" => "g.name",
        "location" => "lower(coalesce(e.location, ''))",
        "frequency" => "e.frequency_months",
        _ => "e.code",
    }
}

#[cfg(feature = "ssr")]
pub(crate) fn push_filters(qb: &mut sqlx::QueryBuilder<'_, sqlx::Postgres>, f: &EquipmentFilter) {
    qb.push(" WHERE e.deleted_at IS NULL");

    let search = crate::server::import::text::clean(&f.search);
    if !search.is_empty() {
        let pattern = format!("%{}%", escape_like(&search));
        qb.push(" AND (e.code ILIKE ").push_bind(pattern.clone());
        qb.push(" OR e.name ILIKE ").push_bind(pattern.clone());
        qb.push(" OR coalesce(e.location, '') ILIKE ").push_bind(pattern.clone());
        qb.push(" OR coalesce(e.model_code, '') ILIKE ").push_bind(pattern);
        qb.push(")");
    }
    if !f.group.is_empty() {
        qb.push(" AND g.name = ").push_bind(f.group.clone());
    }
    if !f.location.is_empty() {
        qb.push(" AND e.location = ").push_bind(f.location.clone());
    }
    if !f.frequency.is_empty() {
        qb.push(" AND e.frequency_label = ").push_bind(f.frequency.clone());
    }
}

#[cfg(feature = "ssr")]
pub const FROM_CLAUSE: &str = " FROM equipment e JOIN equipment_groups g ON g.id = e.group_id";

/// Danh sách thiết bị đã lọc, sắp xếp, phân trang. Mọi vai trò đã đăng nhập đều được xem.
#[server]
pub async fn list_equipment(filter: EquipmentFilter) -> Result<EquipmentRows, ServerFnError> {
    use sqlx::types::Uuid;
    use sqlx::{Postgres, QueryBuilder};

    use crate::api::auth::require_user;
    use crate::server::db;

    require_user().await?;
    let pool = db::pool();

    let page_size = filter.page_size.clamp(10, 100);

    let mut count_qb = QueryBuilder::<Postgres>::new("SELECT count(*)");
    count_qb.push(FROM_CLAUSE);
    push_filters(&mut count_qb, &filter);
    let total: i64 = count_qb
        .build_query_scalar()
        .fetch_one(pool)
        .await
        .map_err(db_error)?;

    // Trang vượt quá số trang hiện có (ví dụ sau khi lọc) thì lùi về trang cuối
    let total_pages = ((total + page_size - 1) / page_size).max(1);
    let page = filter.page.clamp(1, total_pages);

    let mut qb = QueryBuilder::<Postgres>::new(
        "SELECT e.id, e.code, e.name, g.name, e.location, e.model_code, e.frequency_label",
    );
    qb.push(FROM_CLAUSE);
    push_filters(&mut qb, &filter);
    qb.push(" ORDER BY ").push(sort_column(&filter.sort));
    qb.push(if filter.desc { " DESC" } else { " ASC" });
    qb.push(", e.code ASC LIMIT ").push_bind(page_size);
    qb.push(" OFFSET ").push_bind((page - 1) * page_size);

    type Row = (Uuid, String, String, String, Option<String>, Option<String>, String);
    let rows: Vec<Row> = qb
        .build_query_as::<Row>()
        .fetch_all(pool)
        .await
        .map_err(db_error)?;

    let items = rows
        .into_iter()
        .map(|(id, code, name, group_name, location, model_code, frequency_label)| EquipmentItem {
            id: id.to_string(),
            code,
            name,
            group_name,
            location,
            model_code,
            frequency_label,
        })
        .collect();

    Ok(EquipmentRows { items, total, page, page_size })
}

/// Các giá trị có thể chọn trong ô lọc (và danh sách nhóm cho form thêm/sửa).
#[server]
pub async fn equipment_filter_options() -> Result<FilterOptions, ServerFnError> {
    use crate::api::auth::require_user;
    use crate::server::db;

    require_user().await?;
    let pool = db::pool();

    let groups: Vec<String> = sqlx::query_scalar("SELECT name FROM equipment_groups ORDER BY name")
        .fetch_all(pool)
        .await
        .map_err(db_error)?;
    let locations: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT location FROM equipment \
         WHERE deleted_at IS NULL AND location IS NOT NULL ORDER BY location",
    )
    .fetch_all(pool)
    .await
    .map_err(db_error)?;
    let frequencies: Vec<String> = sqlx::query_scalar(
        "SELECT frequency_label FROM equipment WHERE deleted_at IS NULL \
         GROUP BY frequency_label ORDER BY min(frequency_months), frequency_label",
    )
    .fetch_all(pool)
    .await
    .map_err(db_error)?;

    Ok(FilterOptions { groups, locations, frequencies })
}

/// Chi tiết một thiết bị theo mã: thông tin, kế hoạch năm, lịch tuần, lịch sử thay đổi.
/// Trả về `None` nếu không có thiết bị đó (hoặc đã bị ẩn).
#[server]
pub async fn get_equipment_detail(code: String) -> Result<Option<EquipmentDetail>, ServerFnError> {
    use chrono::{Duration, NaiveDate};
    use sqlx::types::Uuid;

    use crate::api::auth::require_user;
    use crate::server::db;

    require_user().await?;
    let pool = db::pool();

    let code = code.trim().to_string();
    if code.is_empty() || code.len() > 64 {
        return Ok(None);
    }

    type Row = (Uuid, String, String, String, Option<String>, Option<String>, Option<String>, String, i64);
    let row: Option<Row> = sqlx::query_as(
        "SELECT e.id, e.code, e.name, g.name, e.location, e.model_code, e.type_label, e.frequency_label, \
                (extract(epoch from e.updated_at) * 1000000)::bigint \
         FROM equipment e JOIN equipment_groups g ON g.id = e.group_id \
         WHERE upper(e.code) = upper($1) AND e.deleted_at IS NULL",
    )
    .bind(&code)
    .fetch_optional(pool)
    .await
    .map_err(db_error)?;
    let Some((id, code, name, group_name, location, model_code, type_label, frequency_label, version)) = row
    else {
        return Ok(None);
    };

    let plan_rows: Vec<(i32, String, Vec<i16>)> = sqlx::query_as(
        "SELECT p.year, p.source, \
                coalesce(array_agg(m.month ORDER BY m.month) FILTER (WHERE m.month IS NOT NULL), ARRAY[]::int2[]) \
         FROM maintenance_plans p LEFT JOIN plan_months m ON m.plan_id = p.id \
         WHERE p.equipment_id = $1 \
         GROUP BY p.id, p.year, p.source ORDER BY p.year DESC",
    )
    .bind(id)
    .fetch_all(pool)
    .await
    .map_err(db_error)?;
    let plans = plan_rows
        .into_iter()
        .map(|(year, source, months)| PlanYear { year, source, months })
        .collect();

    let week_rows: Vec<(i32, i16, NaiveDate, Option<String>, String)> = sqlx::query_as(
        "SELECT week_year, iso_week, week_start, form, source \
         FROM maintenance_schedules WHERE equipment_id = $1 ORDER BY week_start",
    )
    .bind(id)
    .fetch_all(pool)
    .await
    .map_err(db_error)?;
    let weeks = week_rows
        .into_iter()
        .map(|(year, week, start, form, source)| {
            let end = start.checked_add_signed(Duration::days(6)).unwrap_or(start);
            WeekEntry {
                label: format!(
                    "Tuần {week}/{year} · {} – {}",
                    start.format("%d/%m"),
                    end.format("%d/%m/%Y")
                ),
                source,
                form,
            }
        })
        .collect();

    let history_rows: Vec<(String, Option<String>, String, Option<String>)> = sqlx::query_as(
        "SELECT h.action, h.summary, \
                to_char(h.created_at AT TIME ZONE 'Asia/Ho_Chi_Minh', 'DD/MM/YYYY HH24:MI'), \
                u.full_name \
         FROM maintenance_history h LEFT JOIN users u ON u.id = h.user_id \
         WHERE h.entity_type = 'equipment' AND h.entity_id = $1 \
         ORDER BY h.created_at DESC LIMIT 20",
    )
    .bind(id)
    .fetch_all(pool)
    .await
    .map_err(db_error)?;
    let history = history_rows
        .into_iter()
        .map(|(action, summary, when, who)| HistoryEntry { action, summary, when, who })
        .collect();

    Ok(Some(EquipmentDetail {
        id: id.to_string(),
        version,
        code,
        name,
        group_name,
        location,
        model_code,
        type_label,
        frequency_label,
        plans,
        weeks,
        history,
    }))
}

/// Thêm thiết bị. Chỉ Editor và Admin.
#[server]
pub async fn create_equipment(input: EquipmentInput) -> Result<MutationResult, ServerFnError> {
    use crate::api::auth::require_editor;
    use crate::server::db;
    use crate::server::equipment as service;
    use crate::server::equipment::ServiceError;

    let Ok(user) = require_editor().await else {
        return Ok(MutationResult::failure(DENIED));
    };
    match service::create(db::pool(), user.id, &input).await {
        Ok(code) => Ok(MutationResult {
            ok: true,
            message: format!("Đã thêm thiết bị {code}"),
            code,
        }),
        Err(ServiceError::Db(e)) => Err(db_error(e)),
        Err(e) => Ok(MutationResult::failure(e.to_string())),
    }
}

/// Sửa thiết bị. Chỉ Editor và Admin. `version` là phiên bản lúc mở form.
#[server]
pub async fn update_equipment(
    id: String,
    version: i64,
    input: EquipmentInput,
) -> Result<MutationResult, ServerFnError> {
    use sqlx::types::Uuid;

    use crate::api::auth::require_editor;
    use crate::server::db;
    use crate::server::equipment as service;
    use crate::server::equipment::ServiceError;

    let Ok(user) = require_editor().await else {
        return Ok(MutationResult::failure(DENIED));
    };
    let Ok(id) = id.parse::<Uuid>() else {
        return Ok(MutationResult::failure("Mã nội bộ của thiết bị không hợp lệ."));
    };
    match service::update(db::pool(), user.id, id, version, &input).await {
        Ok(code) => Ok(MutationResult {
            ok: true,
            message: format!("Đã lưu thay đổi của thiết bị {code}"),
            code,
        }),
        Err(ServiceError::Db(e)) => Err(db_error(e)),
        Err(e) => Ok(MutationResult::failure(e.to_string())),
    }
}

/// Ẩn thiết bị (không xóa). Chỉ Editor và Admin.
#[server]
pub async fn hide_equipment(id: String, version: i64) -> Result<MutationResult, ServerFnError> {
    use sqlx::types::Uuid;

    use crate::api::auth::require_editor;
    use crate::server::db;
    use crate::server::equipment as service;
    use crate::server::equipment::ServiceError;

    let Ok(user) = require_editor().await else {
        return Ok(MutationResult::failure(DENIED));
    };
    let Ok(id) = id.parse::<Uuid>() else {
        return Ok(MutationResult::failure("Mã nội bộ của thiết bị không hợp lệ."));
    };
    match service::hide(db::pool(), user.id, id, version).await {
        Ok(code) => Ok(MutationResult {
            ok: true,
            message: format!("Đã ẩn thiết bị {code}"),
            code,
        }),
        Err(ServiceError::Db(e)) => Err(db_error(e)),
        Err(e) => Ok(MutationResult::failure(e.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(total: i64, page: i64, items: usize) -> EquipmentRows {
        let item = EquipmentItem {
            id: String::new(),
            code: String::new(),
            name: String::new(),
            group_name: String::new(),
            location: None,
            model_code: None,
            frequency_label: String::new(),
        };
        EquipmentRows { items: vec![item; items], total, page, page_size: 25 }
    }

    #[test]
    fn pages_and_ranges() {
        assert_eq!(rows(494, 1, 25).total_pages(), 20);
        assert_eq!(rows(494, 20, 19).range(), (476, 494));
        assert_eq!(rows(0, 1, 0).total_pages(), 1);
        assert_eq!(rows(0, 1, 0).range(), (0, 0));
        assert_eq!(rows(25, 1, 25).total_pages(), 1);
    }

    #[test]
    fn source_labels() {
        assert_eq!(source_label("IMPORT"), "Nhập từ CSV");
        assert_eq!(source_label("FROM_ANNUAL"), "Sinh từ kế hoạch năm");
        assert_eq!(source_label("khác"), "Không rõ nguồn");
    }

    #[cfg(feature = "ssr")]
    #[test]
    fn like_patterns_are_escaped() {
        assert_eq!(escape_like("50%_a\\b"), "50\\%\\_a\\\\b");
        assert_eq!(escape_like("bình thường"), "bình thường");
    }

    #[cfg(feature = "ssr")]
    #[test]
    fn sort_columns_come_from_whitelist() {
        assert_eq!(sort_column("name"), "lower(e.name)");
        // Giá trị lạ (kể cả mã độc) luôn rơi về cột mặc định
        assert_eq!(sort_column("code; DROP TABLE users"), "e.code");
    }
}