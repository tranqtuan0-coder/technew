use std::collections::{BTreeMap, HashMap};

use super::csv_util::{cell, column_map, find_header_row, is_blank, is_mark, read_rows, require_column};
use super::report::Issue;
use super::text::{clean, clean_opt, expected_marks, key, parse_frequency};

#[derive(Clone, Debug)]
pub struct AnnualRow {
    /// Số dòng trong file CSV.
    pub line: usize,
    pub code: String,
    pub name: String,
    pub frequency_label: String,
    pub frequency_months: Option<i32>,
    pub group: String,
    pub location: Option<String>,
    pub model_code: Option<String>,
    pub type_label: Option<String>,
    /// Các tháng có kế hoạch (1..=12), tương ứng ô "X".
    pub months: Vec<u8>,
    /// Nếu ID trùng với một dòng phía trên: số dòng đó. Dòng trùng KHÔNG bị xóa.
    pub duplicate_of: Option<usize>,
}

#[derive(Debug)]
pub struct AnnualData {
    pub year: Option<i32>,
    pub rows: Vec<AnnualRow>,
    pub blank_rows: usize,
    pub issues: Vec<Issue>,
}

impl AnnualData {
    pub fn group_counts(&self) -> BTreeMap<String, usize> {
        let mut counts = BTreeMap::new();
        for r in &self.rows {
            *counts.entry(r.group.clone()).or_insert(0) += 1;
        }
        counts
    }
}

/// Tìm năm ở các dòng phía trên bảng: ô "Năm" và số nằm sau nó.
fn detect_year(rows: &[Vec<String>]) -> Option<i32> {
    let label = key("NĂM");
    for row in rows {
        for (i, c) in row.iter().enumerate() {
            if key(c) == label {
                if let Some(year) = row[i + 1..]
                    .iter()
                    .find_map(|v| clean(v).parse::<i32>().ok())
                {
                    return Some(year);
                }
            }
        }
    }
    None
}

pub fn parse_annual(bytes: &[u8]) -> Result<AnnualData, String> {
    let rows = read_rows(bytes)?;
    let header_idx = find_header_row(&rows, "ID THIẾT BỊ")
        .ok_or("Không tìm thấy dòng tiêu đề (cột \"ID THIẾT BỊ\") trong file kế hoạch năm")?;

    let map = column_map(&rows[header_idx]);
    let col_code = require_column(&map, "ID THIẾT BỊ")?;
    let col_name = require_column(&map, "TÊN THIẾT BỊ")?;
    let col_freq = require_column(&map, "TẦN SUẤT BẢO TRÌ")?;
    let col_group = require_column(&map, "NHÓM THIẾT BỊ")?;
    let col_location = map.get(&key("VỊ TRÍ")).copied();
    let col_model = map.get(&key("MÃ THIẾT BỊ")).copied();
    let col_type = map.get(&key("LOẠI THIẾT BỊ")).copied();

    let mut month_cols = Vec::with_capacity(12);
    for m in 1..=12 {
        month_cols.push(require_column(&map, &format!("T{m}"))?);
    }

    let mut issues = Vec::new();
    let year = detect_year(&rows[..header_idx]);
    if year.is_none() {
        issues.push(Issue::warning(
            0,
            "Không tìm thấy năm của kế hoạch (ô \"Năm\" phía trên bảng); cần nhập năm khi import",
        ));
    }

    let mut parsed: Vec<AnnualRow> = Vec::new();
    let mut blank_rows = 0;
    let mut first_line_of: HashMap<String, usize> = HashMap::new();

    for (idx, row) in rows.iter().enumerate().skip(header_idx + 1) {
        let line = idx + 1;
        if is_blank(row) {
            blank_rows += 1;
            continue;
        }

        let code = clean(cell(row, col_code));
        let name = clean(cell(row, col_name));
        let frequency_label = clean(cell(row, col_freq));
        let group = clean(cell(row, col_group));

        let mut missing = Vec::new();
        if code.is_empty() {
            missing.push("ID THIẾT BỊ");
        }
        if name.is_empty() {
            missing.push("TÊN THIẾT BỊ");
        }
        if frequency_label.is_empty() {
            missing.push("TẦN SUẤT BẢO TRÌ");
        }
        if group.is_empty() {
            missing.push("NHÓM THIẾT BỊ");
        }
        if !missing.is_empty() {
            issues.push(Issue::error(
                line,
                format!("Thiếu {}: dòng này không được nhập", missing.join(", ")),
            ));
            continue;
        }

        let frequency_months = parse_frequency(&frequency_label);
        if frequency_months.is_none() {
            issues.push(Issue::warning(
                line,
                format!("{code}: không hiểu tần suất \"{frequency_label}\""),
            ));
        }

        let mut months = Vec::new();
        for (m, &col) in month_cols.iter().enumerate() {
            let value = clean(cell(row, col));
            if value.is_empty() {
                continue;
            }
            if is_mark(&value) {
                months.push((m + 1) as u8);
            } else {
                issues.push(Issue::warning(
                    line,
                    format!("{code}: ô T{} có giá trị lạ \"{value}\", đã bỏ qua", m + 1),
                ));
            }
        }

        if let Some(expected) = frequency_months.and_then(expected_marks) {
            if months.len() != expected {
                issues.push(Issue::warning(
                    line,
                    format!(
                        "{code}: tần suất \"{frequency_label}\" thường có {expected} tháng bảo trì nhưng file đánh dấu {}",
                        months.len()
                    ),
                ));
            }
        }

        let code_key = key(&code);
        let existing = first_line_of.get(&code_key).copied();
        let duplicate_of = match existing {
            Some(first) => {
                issues.push(Issue::error(
                    line,
                    format!("{code}: trùng ID với dòng {first}, cần chọn cách xử lý"),
                ));
                Some(first)
            }
            None => {
                first_line_of.insert(code_key, line);
                None
            }
        };

        parsed.push(AnnualRow {
            line,
            code,
            name,
            frequency_label,
            frequency_months,
            group,
            location: col_location.and_then(|c| clean_opt(cell(row, c))),
            model_code: col_model.and_then(|c| clean_opt(cell(row, c))),
            type_label: col_type.and_then(|c| clean_opt(cell(row, c))),
            months,
            duplicate_of,
        });
    }

    // Cảnh báo nếu cùng một nhóm nhưng viết khác nhau (ví dụ "Điện lạnh" và "ĐIỆN LẠNH")
    let mut spellings: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for r in &parsed {
        let variants = spellings.entry(key(&r.group)).or_default();
        if !variants.contains(&r.group) {
            variants.push(r.group.clone());
        }
    }
    for variants in spellings.values().filter(|v| v.len() > 1) {
        issues.push(Issue::warning(
            0,
            format!("Nhóm thiết bị viết không thống nhất: {}", variants.join(" / ")),
        ));
    }

    Ok(AnnualData {
        year,
        rows: parsed,
        blank_rows,
        issues,
    })
}