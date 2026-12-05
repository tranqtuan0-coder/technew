use serde::Deserialize;

use crate::api::annual::AnnualFilter;
use crate::api::equipment::EquipmentFilter;
use crate::api::execution::ExecutionFilter;
use crate::api::monthly::MonthlyFilter;

/// Các bộ dữ liệu có thể xuất: (mã dùng trong đường dẫn, tên hiển thị, mô tả).
pub const DATASETS: [(&str, &str, &str); 4] = [
    (
        "equipment",
        "Danh sách thiết bị",
        "Toàn bộ thiết bị đang quản lý: ID, tên, nhóm, vị trí, mã thiết bị, tần suất.",
    ),
    (
        "annual",
        "Kế hoạch bảo trì năm",
        "Mỗi thiết bị một dòng với các tháng T1 đến T12 (ô X). Cùng dạng với file nhập nên có thể nhập lại.",
    ),
    (
        "monthly",
        "Lịch tuần của một tháng",
        "Các tuần ISO của tháng và những thiết bị có lịch trong từng tuần (ô X).",
    ),
    (
        "executions",
        "Thực hiện bảo trì",
        "Từng lịch tuần kèm trạng thái, hạn, ngày thực tế, người phụ trách và ghi chú.",
    ),
];

/// Tham số trên đường dẫn `/export/...`. Trường nào vắng thì lấy giá trị mặc định.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ExportParams {
    /// "csv" hoặc "xlsx"
    pub format: String,
    pub year: i32,
    pub month: i32,
    pub search: String,
    pub group: String,
    pub location: String,
    pub frequency: String,
    pub status: String,
    pub sort: String,
    pub desc: bool,
}

/// Mã hóa phần trăm (UTF-8) để đưa chuỗi, kể cả tiếng Việt, vào đường dẫn.
pub fn urlencode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Ghép các cặp khóa=giá trị; bỏ qua giá trị rỗng.
fn build(pairs: &[(&str, String)]) -> String {
    pairs
        .iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(k, v)| format!("{k}={}", urlencode(v)))
        .collect::<Vec<_>>()
        .join("&")
}

pub fn equipment_query(f: &EquipmentFilter) -> String {
    build(&[
        ("search", f.search.clone()),
        ("group", f.group.clone()),
        ("location", f.location.clone()),
        ("frequency", f.frequency.clone()),
        ("sort", f.sort.clone()),
        ("desc", if f.desc { "true".to_string() } else { String::new() }),
    ])
}

pub fn annual_query(year: i32, f: &AnnualFilter) -> String {
    build(&[
        ("year", year.to_string()),
        ("search", f.search.clone()),
        ("group", f.group.clone()),
    ])
}

pub fn monthly_query(year: i32, month: i32, f: &MonthlyFilter) -> String {
    build(&[
        ("year", year.to_string()),
        ("month", month.to_string()),
        ("search", f.search.clone()),
        ("group", f.group.clone()),
    ])
}

pub fn executions_query(year: i32, f: &ExecutionFilter) -> String {
    build(&[
        ("year", year.to_string()),
        ("month", if f.month > 0 { f.month.to_string() } else { String::new() }),
        ("status", f.status.clone()),
        ("search", f.search.clone()),
        ("group", f.group.clone()),
    ])
}

/// Đường dẫn tải xuống đầy đủ, ví dụ `/export/annual?format=xlsx&year=2027`.
pub fn export_href(dataset: &str, format: &str, query: &str) -> String {
    if query.is_empty() {
        format!("/export/{dataset}?format={format}")
    } else {
        format!("/export/{dataset}?format={format}&{query}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_encoding_handles_vietnamese_and_reserved_characters() {
        assert_eq!(urlencode("abc-_.~123"), "abc-_.~123");
        assert_eq!(urlencode("a b"), "a%20b");
        assert_eq!(urlencode("&=#?"), "%26%3D%23%3F");
        assert_eq!(urlencode("Điện"), "%C4%90i%E1%BB%87n"); // UTF-8: Đ = C4 90, ệ = E1 BB 87
    }

    #[test]
    fn queries_skip_empty_values() {
        assert_eq!(equipment_query(&EquipmentFilter::default()), "sort=code");

        let f = EquipmentFilter {
            search: "Vino".into(),
            group: "NUOC".into(),
            desc: true,
            ..Default::default()
        };
        assert_eq!(equipment_query(&f), "search=Vino&group=NUOC&sort=code&desc=true");

        assert_eq!(annual_query(2027, &AnnualFilter::default()), "year=2027");
        assert_eq!(
            monthly_query(2026, 10, &MonthlyFilter::default()),
            "year=2026&month=10"
        );
    }

    #[test]
    fn execution_query_omits_whole_year_month() {
        assert_eq!(executions_query(2026, &ExecutionFilter::default()), "year=2026");
        let f = ExecutionFilter { month: 10, status: "OVERDUE".into(), ..Default::default() };
        assert_eq!(executions_query(2026, &f), "year=2026&month=10&status=OVERDUE");
    }

    #[test]
    fn hrefs() {
        assert_eq!(
            export_href("annual", "xlsx", "year=2027"),
            "/export/annual?format=xlsx&year=2027"
        );
        assert_eq!(export_href("equipment", "csv", ""), "/export/equipment?format=csv");
    }

    #[test]
    fn all_datasets_have_unique_codes() {
        let codes: std::collections::HashSet<&str> = DATASETS.iter().map(|d| d.0).collect();
        assert_eq!(codes.len(), DATASETS.len());
    }
}