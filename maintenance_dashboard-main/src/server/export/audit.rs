use serde_json::{json, Map, Value};
use sqlx::types::Uuid;
use sqlx::PgPool;

use crate::api::execution::status_label;
use crate::api::export::{ExportParams, DATASETS};

/// Chỉ lưu những bộ lọc có giá trị, mỗi giá trị tối đa 200 ký tự.
pub fn params_json(p: &ExportParams) -> Value {
    let mut map = Map::new();
    if p.year > 0 {
        map.insert("year".to_string(), json!(p.year));
    }
    if p.month > 0 {
        map.insert("month".to_string(), json!(p.month));
    }
    for (key, value) in [
        ("search", &p.search),
        ("group", &p.group),
        ("location", &p.location),
        ("frequency", &p.frequency),
        ("status", &p.status),
    ] {
        let value = value.trim();
        if !value.is_empty() {
            map.insert(key.to_string(), json!(value.chars().take(200).collect::<String>()));
        }
    }
    Value::Object(map)
}

/// Ghi một lần tải dữ liệu vào nhật ký (bảng chỉ cho thêm, không cho sửa hay xóa).
pub async fn record(
    pool: &PgPool,
    user_id: Uuid,
    dataset: &str,
    format: &str,
    rows: usize,
    p: &ExportParams,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO export_logs (user_id, dataset, format, row_count, params) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(user_id)
    .bind(dataset)
    .bind(format)
    .bind(rows as i32)
    .bind(params_json(p))
    .execute(pool)
    .await?;
    Ok(())
}

/// Tên hiển thị của bộ dữ liệu.
pub fn dataset_label(code: &str) -> String {
    DATASETS
        .iter()
        .find(|d| d.0 == code)
        .map(|d| d.1.to_string())
        .unwrap_or_else(|| code.to_string())
}

/// Mô tả bộ lọc đã dùng, ví dụ "Năm 2027 · Nhóm: NƯỚC · Tìm: Vino".
pub fn params_label(raw: &str) -> String {
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(raw) else {
        return "Không rõ".to_string();
    };
    let text = |key: &str| map.get(key).and_then(Value::as_str).filter(|s| !s.is_empty());
    let number = |key: &str| map.get(key).and_then(Value::as_i64);

    let mut parts = Vec::new();
    if let Some(y) = number("year") {
        parts.push(format!("Năm {y}"));
    }
    if let Some(m) = number("month") {
        parts.push(format!("Tháng {m}"));
    }
    if let Some(v) = text("group") {
        parts.push(format!("Nhóm: {v}"));
    }
    if let Some(v) = text("location") {
        parts.push(format!("Vị trí: {v}"));
    }
    if let Some(v) = text("frequency") {
        parts.push(format!("Tần suất: {v}"));
    }
    if let Some(v) = text("status") {
        parts.push(format!("Trạng thái: {}", status_label(v)));
    }
    if let Some(v) = text("search") {
        parts.push(format!("Tìm: {v}"));
    }
    if parts.is_empty() {
        "Không lọc".to_string()
    } else {
        parts.join(" · ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_non_empty_filters_are_stored() {
        let p = ExportParams {
            year: 2027,
            group: "NƯỚC".into(),
            search: "  ".into(),
            ..Default::default()
        };
        let json = params_json(&p);
        assert_eq!(json["year"], 2027);
        assert_eq!(json["group"], "NƯỚC");
        assert!(json.get("search").is_none());
        assert!(json.get("month").is_none());
        assert_eq!(params_json(&ExportParams::default()), json!({}));
    }

    #[test]
    fn long_values_are_cut() {
        let p = ExportParams { search: "x".repeat(500), ..Default::default() };
        assert_eq!(params_json(&p)["search"].as_str().unwrap().chars().count(), 200);
    }

    #[test]
    fn labels_are_readable() {
        assert_eq!(params_label("{}"), "Không lọc");
        assert_eq!(
            params_label(r#"{"year":2027,"group":"NƯỚC","search":"Vino"}"#),
            "Năm 2027 · Nhóm: NƯỚC · Tìm: Vino"
        );
        assert_eq!(
            params_label(r#"{"year":2026,"month":10,"status":"OVERDUE"}"#),
            "Năm 2026 · Tháng 10 · Trạng thái: Quá hạn"
        );
        assert_eq!(params_label("không phải json"), "Không rõ");
    }

    #[test]
    fn dataset_labels() {
        assert_eq!(dataset_label("annual"), "Kế hoạch bảo trì năm");
        assert_eq!(dataset_label("lạ"), "lạ");
    }
}