use std::collections::HashMap;

use chrono::{NaiveDate, Weekday};

use super::annual::{AnnualData, AnnualRow};
use super::csv_util::{cell, column_map, find_header_row, is_blank, is_mark, read_rows, require_column};
use super::report::Issue;
use super::text::{clean, clean_opt, key};

#[derive(Clone, Debug)]
pub struct WeeklyRow {
    pub line: usize,
    pub code: String,
    pub group: String,
    pub name: String,
    pub form: Option<String>,
    pub frequency_label: String,
    /// Các số tuần có "X".
    pub weeks: Vec<u32>,
}

#[derive(Debug)]
pub struct WeeklyData {
    pub year: i32,
    /// (số tuần, ngày thứ Hai của tuần đó theo ISO 8601)
    pub week_starts: Vec<(u32, NaiveDate)>,
    pub rows: Vec<WeeklyRow>,
    pub blank_rows: usize,
    pub issues: Vec<Issue>,
}

/// `year` là năm ISO của các cột "TUẦN n" (do người dùng xác nhận).
pub fn parse_weekly(bytes: &[u8], year: i32) -> Result<WeeklyData, String> {
    let rows = read_rows(bytes)?;
    let header_idx = find_header_row(&rows, "ID THIẾT BỊ")
        .ok_or("Không tìm thấy dòng tiêu đề (cột \"ID THIẾT BỊ\") trong file lịch tháng")?;
    let header = &rows[header_idx];

    let map = column_map(header);
    let col_code = require_column(&map, "ID THIẾT BỊ")?;
    let col_group = require_column(&map, "NHÓM THIẾT BỊ")?;
    let col_name = require_column(&map, "TÊN THIẾT BỊ")?;
    let col_freq = require_column(&map, "TẦN SUẤT BẢO TRÌ")?;
    let col_form = map.get(&key("HÌNH THỨC")).copied();

    // Các cột "TUẦN <số>"
    let mut week_cols: Vec<(u32, usize)> = Vec::new();
    for (i, c) in header.iter().enumerate() {
        if let Some(rest) = key(c).strip_prefix("TUẦN ") {
            if let Ok(week) = rest.trim().parse::<u32>() {
                week_cols.push((week, i));
            }
        }
    }
    if week_cols.is_empty() {
        return Err("Không tìm thấy cột nào dạng \"TUẦN <số>\" trong file lịch tháng".to_string());
    }

    let mut week_starts = Vec::new();
    for &(week, _) in &week_cols {
        let start = NaiveDate::from_isoywd_opt(year, week, Weekday::Mon)
            .ok_or_else(|| format!("Tuần {week} không tồn tại trong năm ISO {year}"))?;
        week_starts.push((week, start));
    }

    let mut issues = Vec::new();
    let mut parsed = Vec::new();
    let mut blank_rows = 0;

    for (idx, row) in rows.iter().enumerate().skip(header_idx + 1) {
        let line = idx + 1;
        if is_blank(row) {
            blank_rows += 1;
            continue;
        }

        let code = clean(cell(row, col_code));
        let name = clean(cell(row, col_name));
        if code.is_empty() || name.is_empty() {
            issues.push(Issue::error(
                line,
                "Thiếu ID hoặc tên thiết bị: dòng này không được nhập",
            ));
            continue;
        }

        let mut weeks = Vec::new();
        for &(week, col) in &week_cols {
            let value = clean(cell(row, col));
            if value.is_empty() {
                continue;
            }
            if is_mark(&value) {
                weeks.push(week);
            } else {
                issues.push(Issue::warning(
                    line,
                    format!("{code}: ô tuần {week} có giá trị lạ \"{value}\", đã bỏ qua"),
                ));
            }
        }
        if weeks.is_empty() {
            issues.push(Issue::warning(line, format!("{code}: không có tuần nào được đánh dấu")));
        }

        parsed.push(WeeklyRow {
            line,
            code,
            group: clean(cell(row, col_group)),
            name,
            form: col_form.and_then(|c| clean_opt(cell(row, c))),
            frequency_label: clean(cell(row, col_freq)),
            weeks,
        });
    }

    Ok(WeeklyData {
        year,
        week_starts,
        rows: parsed,
        blank_rows,
        issues,
    })
}

// ---------------------------------------------------------------------------
// Ghép lịch tuần với danh sách thiết bị (file kế hoạch năm là chuẩn)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MatchStatus {
    /// ID và tên đều khớp với file kế hoạch.
    Exact,
    /// ID không khớp tên, nhưng tìm được đúng 1 thiết bị trùng tên: ĐỀ XUẤT ghép (cần người dùng duyệt).
    Remapped { to_code: String },
    /// Không ghép được: cần người dùng quyết định.
    Unresolved { reason: String },
}

#[derive(Debug)]
pub struct WeeklyMatch {
    /// Vị trí trong `WeeklyData::rows`.
    pub row_index: usize,
    pub status: MatchStatus,
}

#[derive(Debug)]
pub struct Reconciliation {
    pub matches: Vec<WeeklyMatch>,
    pub issues: Vec<Issue>,
}

impl Reconciliation {
    pub fn count(&self, pred: impl Fn(&MatchStatus) -> bool) -> usize {
        self.matches.iter().filter(|m| pred(&m.status)).count()
    }
}

fn narrow_by_group<'a>(candidates: Vec<&'a AnnualRow>, group: &str) -> Vec<&'a AnnualRow> {
    if candidates.len() <= 1 {
        return candidates;
    }
    let wanted = key(group);
    let same: Vec<&AnnualRow> = candidates
        .iter()
        .copied()
        .filter(|r| key(&r.group) == wanted)
        .collect();
    if same.is_empty() {
        candidates
    } else {
        same
    }
}

pub fn reconcile(annual: &AnnualData, weekly: &WeeklyData) -> Reconciliation {
    // Chỉ dùng các dòng không bị đánh dấu trùng ID
    let usable: Vec<&AnnualRow> = annual
        .rows
        .iter()
        .filter(|r| r.duplicate_of.is_none())
        .collect();

    let by_code: HashMap<String, &AnnualRow> =
        usable.iter().map(|r| (key(&r.code), *r)).collect();
    let mut by_name: HashMap<String, Vec<&AnnualRow>> = HashMap::new();
    for r in &usable {
        by_name.entry(key(&r.name)).or_default().push(*r);
    }

    let mut matches = Vec::new();
    let mut issues = Vec::new();
    let mut targets: HashMap<String, Vec<usize>> = HashMap::new();

    for (row_index, row) in weekly.rows.iter().enumerate() {
        let name_key = key(&row.name);
        let by_id = by_code.get(&key(&row.code)).copied();

        let status = match by_id {
            Some(a) if key(&a.name) == name_key => MatchStatus::Exact,
            _ => {
                let found = by_name.get(&name_key).cloned().unwrap_or_default();
                let candidates = narrow_by_group(found, &row.group);
                match candidates.as_slice() {
                    [only] => MatchStatus::Remapped {
                        to_code: only.code.clone(),
                    },
                    [] => MatchStatus::Unresolved {
                        reason: "Không có thiết bị nào trùng tên trong file kế hoạch".to_string(),
                    },
                    many => MatchStatus::Unresolved {
                        reason: format!(
                            "Có {} thiết bị trùng tên ({}), cần chọn thủ công",
                            many.len(),
                            many.iter().map(|r| r.code.as_str()).collect::<Vec<_>>().join(", ")
                        ),
                    },
                }
            }
        };

        let target: Option<&AnnualRow> = match &status {
            MatchStatus::Exact => by_id,
            MatchStatus::Remapped { to_code } => by_code.get(&key(to_code)).copied(),
            MatchStatus::Unresolved { .. } => None,
        };

        match &status {
            MatchStatus::Exact => {}
            MatchStatus::Remapped { to_code } => {
                let was = match by_id {
                    Some(a) => format!("ID này trong file kế hoạch là \"{}\"", a.name),
                    None => "ID này không có trong file kế hoạch".to_string(),
                };
                issues.push(Issue::warning(
                    row.line,
                    format!(
                        "{}: {was}, nhưng dòng ghi tên \"{}\" (trùng với {to_code}) → đề xuất ghép vào {to_code}",
                        row.code, row.name
                    ),
                ));
            }
            MatchStatus::Unresolved { reason } => {
                issues.push(Issue::error(
                    row.line,
                    format!("{} \"{}\": {reason}", row.code, row.name),
                ));
            }
        }

        if let Some(t) = target {
            targets.entry(key(&t.code)).or_default().push(row.line);
            if !row.group.is_empty() && key(&row.group) != key(&t.group) {
                issues.push(Issue::warning(
                    row.line,
                    format!("{}: nhóm \"{}\" khác file kế hoạch (\"{}\")", t.code, row.group, t.group),
                ));
            }
            if !row.frequency_label.is_empty()
                && key(&row.frequency_label) != key(&t.frequency_label)
            {
                issues.push(Issue::warning(
                    row.line,
                    format!(
                        "{}: tần suất \"{}\" khác file kế hoạch (\"{}\")",
                        t.code, row.frequency_label, t.frequency_label
                    ),
                ));
            }
        }

        matches.push(WeeklyMatch { row_index, status });
    }

    // Hai dòng lịch tháng cùng trỏ về một thiết bị là mâu thuẫn
    for (code, lines) in &targets {
        if lines.len() > 1 {
            for &line in lines {
                issues.push(Issue::error(
                    line,
                    format!("Nhiều dòng lịch tháng cùng trỏ về thiết bị {code} (các dòng {lines:?})"),
                ));
            }
        }
    }

    Reconciliation { matches, issues }
}