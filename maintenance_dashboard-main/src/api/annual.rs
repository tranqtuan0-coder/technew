use std::collections::HashMap;

use leptos::prelude::*;
use serde::{Deserialize, Serialize};

use crate::api::equipment::MutationResult;

pub const DEFAULT_ANNUAL_PAGE_SIZE: i64 = 30;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnnualFilter {
    pub search: String,
    /// Tên nhóm; rỗng = tất cả
    pub group: String,
    /// Chỉ những thiết bị chưa có kế hoạch trong năm đang chọn
    pub missing_only: bool,
    /// Bắt đầu từ 1
    pub page: i64,
    pub page_size: i64,
}

impl Default for AnnualFilter {
    fn default() -> Self {
        Self {
            search: String::new(),
            group: String::new(),
            missing_only: false,
            page: 1,
            page_size: DEFAULT_ANNUAL_PAGE_SIZE,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnnualItem {
    pub id: String,
    pub code: String,
    pub name: String,
    pub group_name: String,
    pub frequency_label: String,
    pub frequency_months: Option<i32>,
    pub has_plan: bool,
    /// Phiên bản của kế hoạch (0 nếu chưa có), để phát hiện có người khác vừa sửa.
    pub plan_version: i64,
    /// Các tháng có bảo trì (1..=12), đã sắp xếp.
    pub months: Vec<i16>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnnualRows {
    pub year: i32,
    pub items: Vec<AnnualItem>,
    pub total: i64,
    pub page: i64,
    pub page_size: i64,
    pub planned_devices: i64,
    pub total_devices: i64,
}

impl AnnualRows {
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

/// Một thiết bị cần lưu: danh sách tháng CUỐI CÙNG (không phải phần chênh lệch).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlanChange {
    pub equipment_id: String,
    pub plan_version: i64,
    pub months: Vec<i16>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CopyPreview {
    pub from_year: i32,
    pub to_year: i32,
    pub source_plans: i64,
    pub will_copy_devices: i64,
    pub will_copy_marks: i64,
    pub already_in_target: i64,
}

// ---------------------------------------------------------------------------
// Chỉnh sửa trên trình duyệt (logic thuần, có test)
// ---------------------------------------------------------------------------

/// Thay đổi chưa lưu của một thiết bị.
#[derive(Clone, Debug, PartialEq)]
pub struct DeviceEdit {
    pub code: String,
    pub version: i64,
    /// Các tháng lúc bắt đầu sửa (để so sánh và biết ô nào đã đổi).
    pub original: Vec<i16>,
    /// Các tháng hiện tại sau khi sửa.
    pub months: Vec<i16>,
}

/// Mã nội bộ thiết bị -> thay đổi chưa lưu.
pub type Edits = HashMap<String, DeviceEdit>;

fn sorted(months: &[i16]) -> Vec<i16> {
    let mut v = months.to_vec();
    v.sort_unstable();
    v.dedup();
    v
}

/// (các tháng thêm mới, các tháng bị bỏ) khi đi từ `before` sang `after`.
pub fn diff_months(before: &[i16], after: &[i16]) -> (Vec<i16>, Vec<i16>) {
    let added = after.iter().copied().filter(|m| !before.contains(m)).collect();
    let removed = before.iter().copied().filter(|m| !after.contains(m)).collect();
    (added, removed)
}

pub fn month_list(months: &[i16]) -> String {
    months.iter().map(|m| format!("T{m}")).collect::<Vec<_>>().join(", ")
}

/// Bật/tắt một tháng. Nếu kết quả trở về đúng như ban đầu thì bỏ luôn mục thay đổi.
pub fn toggle_month(edits: &mut Edits, id: &str, code: &str, version: i64, original: &[i16], month: i16) {
    let entry = edits.entry(id.to_string()).or_insert_with(|| DeviceEdit {
        code: code.to_string(),
        version,
        original: sorted(original),
        months: sorted(original),
    });
    if let Some(pos) = entry.months.iter().position(|&m| m == month) {
        entry.months.remove(pos);
    } else {
        entry.months.push(month);
        entry.months.sort_unstable();
    }
    let unchanged = entry.months == entry.original;
    if unchanged {
        edits.remove(id);
    }
}

/// (đang bật, đã thay đổi so với ban đầu) của một ô.
pub fn cell_state(edits: &Edits, id: &str, original: &[i16], month: i16) -> (bool, bool) {
    match edits.get(id) {
        Some(e) => {
            let on = e.months.contains(&month);
            (on, on != e.original.contains(&month))
        }
        None => (original.contains(&month), false),
    }
}

/// Số tháng hiện tại của thiết bị (tính cả thay đổi chưa lưu).
pub fn current_count(edits: &Edits, id: &str, original: &[i16]) -> usize {
    edits.get(id).map(|e| e.months.len()).unwrap_or(original.len())
}

/// (số thiết bị có thay đổi, số lượt thêm, số lượt bỏ)
pub fn change_counts(edits: &Edits) -> (usize, usize, usize) {
    let mut added = 0;
    let mut removed = 0;
    for e in edits.values() {
        let (a, r) = diff_months(&e.original, &e.months);
        added += a.len();
        removed += r.len();
    }
    (edits.len(), added, removed)
}

/// Mô tả một thay đổi, ví dụ "A0001: thêm T3 · bỏ T6".
pub fn describe_edit(edit: &DeviceEdit) -> String {
    let (added, removed) = diff_months(&edit.original, &edit.months);
    let mut parts = Vec::new();
    if !added.is_empty() {
        parts.push(format!("thêm {}", month_list(&added)));
    }
    if !removed.is_empty() {
        parts.push(format!("bỏ {}", month_list(&removed)));
    }
    format!("{}: {}", edit.code, parts.join(" · "))
}

/// Cảnh báo (không chặn) khi số tháng không khớp tần suất. Chỉ áp dụng cho chu kỳ chia hết 12 tháng.
pub fn frequency_warning(label: &str, frequency_months: Option<i32>, count: usize) -> Option<String> {
    let fm = frequency_months?;
    if fm <= 0 || 12 % fm != 0 {
        return None;
    }
    let expected = (12 / fm) as usize;
    (count != expected).then(|| {
        format!("Tần suất {label} thường có {expected} tháng bảo trì, đang chọn {count}")
    })
}

/// Chuyển các thay đổi thành danh sách để gửi lên server (sắp theo mã thiết bị cho ổn định).
pub fn to_changes(edits: &Edits) -> Vec<PlanChange> {
    let mut items: Vec<(&String, &DeviceEdit)> = edits.iter().collect();
    items.sort_by(|a, b| a.1.code.cmp(&b.1.code));
    items
        .into_iter()
        .map(|(id, e)| PlanChange {
            equipment_id: id.clone(),
            plan_version: e.version,
            months: e.months.clone(),
        })
        .collect()
}

/// Mã hóa danh sách thay đổi thành chuỗi gọn: `id|phiên bản|tháng,tháng;id|...`
/// Dùng chuỗi thay vì mảng lồng nhau vì cách mã hóa form mặc định của server function
/// có giới hạn với mảng lớn, mà một lượt lưu có thể có hàng trăm thiết bị.
pub fn encode_changes(changes: &[PlanChange]) -> String {
    changes
        .iter()
        .map(|c| {
            let months = c.months.iter().map(|m| m.to_string()).collect::<Vec<_>>().join(",");
            format!("{}|{}|{}", c.equipment_id, c.plan_version, months)
        })
        .collect::<Vec<_>>()
        .join(";")
}

pub fn decode_changes(text: &str) -> Result<Vec<PlanChange>, String> {
    let bad = || "Dữ liệu thay đổi gửi lên không hợp lệ.".to_string();
    let mut out = Vec::new();
    for part in text.split(';').filter(|p| !p.is_empty()) {
        let mut fields = part.split('|');
        let equipment_id = fields.next().ok_or_else(bad)?.to_string();
        let plan_version = fields.next().ok_or_else(bad)?.parse::<i64>().map_err(|_| bad())?;
        let months_text = fields.next().unwrap_or("");
        if fields.next().is_some() {
            return Err(bad());
        }
        let months = months_text
            .split(',')
            .filter(|m| !m.is_empty())
            .map(|m| m.parse::<i16>().map_err(|_| bad()))
            .collect::<Result<Vec<_>, _>>()?;
        out.push(PlanChange { equipment_id, plan_version, months });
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

#[cfg(feature = "ssr")]
fn check_year(year: i32) -> Result<(), ServerFnError> {
    if (2000..=2100).contains(&year) {
        Ok(())
    } else {
        Err(ServerFnError::new("Năm không hợp lệ"))
    }
}

#[cfg(feature = "ssr")]
pub(crate) fn push_annual_filters(qb: &mut sqlx::QueryBuilder<'_, sqlx::Postgres>, f: &AnnualFilter) {
    qb.push(" WHERE e.deleted_at IS NULL");

    let search = crate::server::import::text::clean(&f.search);
    if !search.is_empty() {
        let pattern = format!("%{}%", crate::api::equipment::escape_like(&search));
        qb.push(" AND (e.code ILIKE ").push_bind(pattern.clone());
        qb.push(" OR e.name ILIKE ").push_bind(pattern.clone());
        qb.push(" OR coalesce(e.location, '') ILIKE ").push_bind(pattern);
        qb.push(")");
    }
    if !f.group.is_empty() {
        qb.push(" AND g.name = ").push_bind(f.group.clone());
    }
    if f.missing_only {
        qb.push(" AND p.id IS NULL");
    }
}

/// Lưới kế hoạch năm: mỗi thiết bị một dòng kèm các tháng có bảo trì. Mọi vai trò đều được xem.
#[server]
pub async fn list_annual_plan(year: i32, filter: AnnualFilter) -> Result<AnnualRows, ServerFnError> {
    use sqlx::types::Uuid;
    use sqlx::{Postgres, QueryBuilder};

    use crate::api::auth::require_user;
    use crate::server::db;

    require_user().await?;
    check_year(year)?;
    let pool = db::pool();
    let page_size = filter.page_size.clamp(10, 100);

    let mut count_qb = QueryBuilder::<Postgres>::new(
        "SELECT count(*) FROM equipment e \
         JOIN equipment_groups g ON g.id = e.group_id \
         LEFT JOIN maintenance_plans p ON p.equipment_id = e.id AND p.year = ",
    );
    count_qb.push_bind(year);
    push_annual_filters(&mut count_qb, &filter);
    let total: i64 = count_qb
        .build_query_scalar()
        .fetch_one(pool)
        .await
        .map_err(db_error)?;

    let total_pages = ((total + page_size - 1) / page_size).max(1);
    let page = filter.page.clamp(1, total_pages);

    let mut qb = QueryBuilder::<Postgres>::new(
        "SELECT e.id, e.code, e.name, g.name, e.frequency_label, e.frequency_months, \
                p.id IS NOT NULL, \
                coalesce((extract(epoch from p.updated_at) * 1000000)::bigint, 0), \
                coalesce(array_agg(m.month ORDER BY m.month) FILTER (WHERE m.month IS NOT NULL), ARRAY[]::int2[]) \
         FROM equipment e \
         JOIN equipment_groups g ON g.id = e.group_id \
         LEFT JOIN maintenance_plans p ON p.equipment_id = e.id AND p.year = ",
    );
    qb.push_bind(year);
    qb.push(" LEFT JOIN plan_months m ON m.plan_id = p.id");
    push_annual_filters(&mut qb, &filter);
    qb.push(
        " GROUP BY e.id, e.code, e.name, g.name, e.frequency_label, e.frequency_months, p.id, p.updated_at \
          ORDER BY e.code LIMIT ",
    );
    qb.push_bind(page_size);
    qb.push(" OFFSET ").push_bind((page - 1) * page_size);

    type Row = (Uuid, String, String, String, String, Option<i32>, bool, i64, Vec<i16>);
    let rows: Vec<Row> = qb
        .build_query_as::<Row>()
        .fetch_all(pool)
        .await
        .map_err(db_error)?;

    let items = rows
        .into_iter()
        .map(
            |(id, code, name, group_name, frequency_label, frequency_months, has_plan, plan_version, months)| {
                AnnualItem {
                    id: id.to_string(),
                    code,
                    name,
                    group_name,
                    frequency_label,
                    frequency_months,
                    has_plan,
                    plan_version,
                    months,
                }
            },
        )
        .collect();

    let (total_devices, planned_devices): (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM equipment WHERE deleted_at IS NULL), \
                (SELECT count(*) FROM maintenance_plans p \
                   JOIN equipment e ON e.id = p.equipment_id AND e.deleted_at IS NULL \
                  WHERE p.year = $1)",
    )
    .bind(year)
    .fetch_one(pool)
    .await
    .map_err(db_error)?;

    Ok(AnnualRows { year, items, total, page, page_size, planned_devices, total_devices })
}

/// Lưu các thay đổi kế hoạch năm. Chỉ Editor và Admin.
/// `changes` là chuỗi do `encode_changes` tạo ra. Tất cả hoặc không gì cả.
#[server]
pub async fn save_annual_plan(year: i32, changes: String) -> Result<MutationResult, ServerFnError> {
    use crate::api::auth::require_editor;
    use crate::server::annual as service;
    use crate::server::db;
    use crate::server::equipment::ServiceError;

    let Ok(user) = require_editor().await else {
        return Ok(MutationResult::failure(DENIED));
    };
    let changes = match decode_changes(&changes) {
        Ok(c) => c,
        Err(m) => return Ok(MutationResult::failure(m)),
    };
    match service::save(db::pool(), user.id, year, &changes).await {
        Ok(o) => Ok(MutationResult {
            ok: true,
            message: format!(
                "Đã lưu kế hoạch năm {year}: {} thiết bị (thêm {}, bỏ {} lượt bảo trì)",
                o.devices, o.added, o.removed
            ),
            code: String::new(),
        }),
        Err(ServiceError::Db(e)) => Err(db_error(e)),
        Err(e) => Ok(MutationResult::failure(e.to_string())),
    }
}

/// Xem trước việc sao chép kế hoạch từ năm này sang năm khác (chưa ghi gì).
#[server]
pub async fn preview_copy_plan(from_year: i32, to_year: i32) -> Result<CopyPreview, ServerFnError> {
    use crate::api::auth::require_user;
    use crate::server::annual as service;
    use crate::server::db;

    require_user().await?;
    check_year(from_year)?;
    check_year(to_year)?;
    service::preview_copy(db::pool(), from_year, to_year)
        .await
        .map_err(db_error)
}

/// Sao chép kế hoạch năm: chỉ tạo cho thiết bị CHƯA có kế hoạch ở năm đích, không ghi đè. Chỉ Editor và Admin.
#[server]
pub async fn copy_annual_plan(from_year: i32, to_year: i32) -> Result<MutationResult, ServerFnError> {
    use crate::api::auth::require_editor;
    use crate::server::annual as service;
    use crate::server::db;
    use crate::server::equipment::ServiceError;

    let Ok(user) = require_editor().await else {
        return Ok(MutationResult::failure(DENIED));
    };
    match service::copy(db::pool(), user.id, from_year, to_year).await {
        Ok((devices, marks)) => Ok(MutationResult {
            ok: true,
            message: format!(
                "Đã tạo kế hoạch năm {to_year} từ năm {from_year}: {devices} thiết bị, {marks} lượt bảo trì"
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

    fn edits_with(code: &str, original: &[i16]) -> Edits {
        let mut e = Edits::new();
        toggle_month(&mut e, "id1", code, 7, original, 99); // 99 chỉ để tạo mục; bỏ ngay bên dưới
        toggle_month(&mut e, "id1", code, 7, original, 99);
        e
    }

    #[test]
    fn toggle_adds_removes_and_reverts() {
        let original = [6, 12];
        let mut edits = Edits::new();

        toggle_month(&mut edits, "a", "A0001", 5, &original, 3); // bật T3
        assert_eq!(edits["a"].months, vec![3, 6, 12]);
        assert_eq!(cell_state(&edits, "a", &original, 3), (true, true));
        assert_eq!(cell_state(&edits, "a", &original, 6), (true, false));

        toggle_month(&mut edits, "a", "A0001", 5, &original, 6); // tắt T6
        assert_eq!(cell_state(&edits, "a", &original, 6), (false, true));
        assert_eq!(change_counts(&edits), (1, 1, 1));
        assert_eq!(describe_edit(&edits["a"]), "A0001: thêm T3 · bỏ T6");

        // Đưa về như ban đầu thì mục thay đổi biến mất
        toggle_month(&mut edits, "a", "A0001", 5, &original, 3);
        toggle_month(&mut edits, "a", "A0001", 5, &original, 6);
        assert!(edits.is_empty());
        assert!(edits_with("X", &original).is_empty());
    }

    #[test]
    fn untouched_cells_show_original() {
        let edits = Edits::new();
        assert_eq!(cell_state(&edits, "x", &[1, 4], 4), (true, false));
        assert_eq!(cell_state(&edits, "x", &[1, 4], 5), (false, false));
        assert_eq!(current_count(&edits, "x", &[1, 4]), 2);
    }

    #[test]
    fn diff_is_symmetric_difference() {
        assert_eq!(diff_months(&[1, 4], &[1, 7]), (vec![7], vec![4]));
        assert_eq!(diff_months(&[], &[2]), (vec![2], vec![]));
        assert_eq!(month_list(&[3, 9]), "T3, T9");
    }

    #[test]
    fn frequency_warnings() {
        assert_eq!(frequency_warning("6 tháng", Some(6), 2), None);
        assert!(frequency_warning("6 tháng", Some(6), 3).is_some());
        assert_eq!(frequency_warning("3 tháng", Some(3), 4), None);
        assert!(frequency_warning("1 tháng", Some(1), 11).is_some());
        assert_eq!(frequency_warning("5 tháng", Some(5), 3), None); // không chia hết 12: không cảnh báo
        assert_eq!(frequency_warning("lạ", None, 3), None);
    }

    #[test]
    fn changes_survive_encoding() {
        let changes = vec![
            PlanChange { equipment_id: "id-1".into(), plan_version: 123, months: vec![1, 4, 7, 10] },
            PlanChange { equipment_id: "id-2".into(), plan_version: 0, months: vec![] },
        ];
        let text = encode_changes(&changes);
        assert_eq!(text, "id-1|123|1,4,7,10;id-2|0|");
        assert_eq!(decode_changes(&text).unwrap(), changes);

        assert!(decode_changes("id|abc|1").is_err()); // phiên bản không phải số
        assert!(decode_changes("id|1|x").is_err()); // tháng không phải số
        assert!(decode_changes("id|1|2|3").is_err()); // thừa trường
        assert_eq!(decode_changes("").unwrap(), vec![]);
    }

    #[test]
    fn page_ranges() {
        let item = AnnualItem {
            id: String::new(),
            code: String::new(),
            name: String::new(),
            group_name: String::new(),
            frequency_label: String::new(),
            frequency_months: None,
            has_plan: false,
            plan_version: 0,
            months: vec![],
        };
        let rows = AnnualRows {
            year: 2027,
            items: vec![item; 14],
            total: 494,
            page: 17,
            page_size: 30,
            planned_devices: 0,
            total_devices: 494,
        };
        assert_eq!(rows.total_pages(), 17);
        assert_eq!(rows.range(), (481, 494));
    }
}