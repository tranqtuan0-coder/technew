use std::collections::HashMap;

use super::text::{clean, key};

/// Đọc toàn bộ file CSV thành các dòng chuỗi. Bỏ BOM UTF-8 nếu có.
pub fn read_rows(bytes: &[u8]) -> Result<Vec<Vec<String>>, String> {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(bytes);
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true) // các dòng có thể có số cột khác nhau
        .from_reader(bytes);

    let mut rows = Vec::new();
    for (i, record) in reader.records().enumerate() {
        let record = record.map_err(|e| {
            format!(
                "Lỗi đọc CSV ở dòng {}: {e}. Hãy chắc chắn file được lưu dạng CSV UTF-8.",
                i + 1
            )
        })?;
        rows.push(record.iter().map(|c| c.to_string()).collect());
    }
    Ok(rows)
}

pub fn is_blank(row: &[String]) -> bool {
    row.iter().all(|c| c.trim().is_empty())
}

/// Lấy nội dung ô; cột không tồn tại thì coi là rỗng.
pub fn cell(row: &[String], col: usize) -> &str {
    row.get(col).map(String::as_str).unwrap_or("")
}

/// Vị trí dòng tiêu đề: dòng đầu tiên có chứa ô tên `first_header`.
pub fn find_header_row(rows: &[Vec<String>], first_header: &str) -> Option<usize> {
    let wanted = key(first_header);
    rows.iter()
        .position(|row| row.iter().any(|c| key(c) == wanted))
}

/// Tên cột (đã chuẩn hóa) -> vị trí cột.
pub fn column_map(header: &[String]) -> HashMap<String, usize> {
    let mut map = HashMap::new();
    for (i, c) in header.iter().enumerate() {
        let k = key(c);
        if !k.is_empty() {
            map.entry(k).or_insert(i);
        }
    }
    map
}

pub fn require_column(map: &HashMap<String, usize>, name: &str) -> Result<usize, String> {
    map.get(&key(name))
        .copied()
        .ok_or_else(|| format!("Thiếu cột \"{name}\" trong file CSV"))
}

/// Nội dung ô là dấu đánh dấu "X" (không phân biệt hoa thường)?
pub fn is_mark(value: &str) -> bool {
    clean(value).eq_ignore_ascii_case("x")
}