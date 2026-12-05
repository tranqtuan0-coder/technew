use sqlx::types::Uuid;
use sqlx::PgPool;

use super::annual::{parse_annual, AnnualData, AnnualRow};
use super::report::{count, Issue, Severity};
use super::text::parse_frequency;
use super::weekly::{parse_weekly, reconcile, MatchStatus};
use super::writer::{import_annual, import_weekly, ImportError};
use crate::api::dashboard::GroupCount;
use crate::api::import::{ImportPreview, IssueDto, RemapDto, WeekPreview};

/// Giới hạn kích thước nội dung file nhập (khớp với giới hạn ở trình duyệt).
pub const MAX_IMPORT_BYTES: usize = 500_000;
const MAX_ISSUES: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Annual,
    Weekly,
}

pub fn parse_kind(kind: &str) -> Option<Kind> {
    match kind {
        "ANNUAL" => Some(Kind::Annual),
        "WEEKLY" => Some(Kind::Weekly),
        _ => None,
    }
}

fn kind_code(kind: Kind) -> &'static str {
    match kind {
        Kind::Annual => "ANNUAL",
        Kind::Weekly => "WEEKLY",
    }
}

/// Tên file chỉ để hiển thị và ghi nhật ký: bỏ ký tự điều khiển và dấu gạch chéo, tối đa 200 ký tự.
pub fn sanitize_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .filter(|c| !c.is_control() && *c != '/' && *c != '\\')
        .take(200)
        .collect();
    let cleaned = cleaned.trim().to_string();
    if cleaned.is_empty() {
        "file.csv".to_string()
    } else {
        cleaned
    }
}

/// Chuỗi rỗng = tự nhận từ file. Có giá trị thì phải là năm hợp lệ.
pub fn parse_year_arg(year: &str) -> Result<Option<i32>, String> {
    let year = year.trim();
    if year.is_empty() {
        return Ok(None);
    }
    match year.parse::<i32>() {
        Ok(y) if (2000..=2100).contains(&y) => Ok(Some(y)),
        _ => Err("Năm không hợp lệ.".to_string()),
    }
}

/// Chuyển các vấn đề sang dạng gửi xuống trình duyệt: lỗi trước, rồi cảnh báo, rồi ghi chú; mỗi nhóm theo số dòng.
/// Tối đa 200 mục; trả thêm cờ cho biết có bị cắt bớt không.
pub fn issue_dtos(issues: &[Issue]) -> (Vec<IssueDto>, bool) {
    let rank = |s: Severity| match s {
        Severity::Error => 0,
        Severity::Warning => 1,
        Severity::Info => 2,
    };
    let mut sorted: Vec<&Issue> = issues.iter().collect();
    sorted.sort_by_key(|i| (rank(i.severity), i.line));
    let truncated = sorted.len() > MAX_ISSUES;
    let dtos = sorted
        .into_iter()
        .take(MAX_ISSUES)
        .map(|i| IssueDto {
            line: i.line,
            severity: match i.severity {
                Severity::Error => "ERROR",
                Severity::Warning => "WARNING",
                Severity::Info => "INFO",
            }
            .to_string(),
            message: i.message.clone(),
        })
        .collect();
    (dtos, truncated)
}

/// Danh sách thiết bị hiện có trong database, dưới dạng `AnnualData` để dùng lại hàm `reconcile`.
/// Nhờ đó lịch tuần được đối chiếu với thiết bị thật trong hệ thống, không phụ thuộc file kế hoạch năm.
async fn load_reference(pool: &PgPool) -> Result<AnnualData, sqlx::Error> {
    let rows: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT e.code, e.name, g.name, e.frequency_label \
         FROM equipment e JOIN equipment_groups g ON g.id = e.group_id \
         WHERE e.deleted_at IS NULL ORDER BY e.code",
    )
    .fetch_all(pool)
    .await?;
    let rows = rows
        .into_iter()
        .map(|(code, name, group, frequency_label)| AnnualRow {
            line: 0,
            frequency_months: parse_frequency(&frequency_label),
            code,
            name,
            group,
            frequency_label,
            location: None,
            model_code: None,
            type_label: None,
            months: Vec::new(),
            duplicate_of: None,
        })
        .collect();
    Ok(AnnualData { year: None, rows, blank_rows: 0, issues: Vec::new() })
}

/// Xem trước: chạy thử toàn bộ (rồi hoàn tác). Vấn đề của dữ liệu người dùng nằm trong `blocked`,
/// chỉ lỗi database mới là `Err`.
pub async fn preview(
    pool: &PgPool,
    actor: Uuid,
    kind: Kind,
    year_arg: Option<i32>,
    file_name: &str,
    text: &str,
) -> Result<ImportPreview, sqlx::Error> {
    let file_name = sanitize_file_name(file_name);
    if text.len() > MAX_IMPORT_BYTES {
        return Ok(ImportPreview::blocked(
            kind_code(kind),
            format!("File quá lớn (tối đa {} KB).", MAX_IMPORT_BYTES / 1000),
        ));
    }
    match kind {
        Kind::Annual => preview_annual(pool, actor, year_arg, &file_name, text).await,
        Kind::Weekly => preview_weekly(pool, actor, year_arg, &file_name, text).await,
    }
}

async fn preview_annual(
    pool: &PgPool,
    actor: Uuid,
    year_arg: Option<i32>,
    file_name: &str,
    text: &str,
) -> Result<ImportPreview, sqlx::Error> {
    let data = match parse_annual(text.as_bytes()) {
        Ok(d) => d,
        Err(m) => return Ok(ImportPreview::blocked("ANNUAL", m)),
    };
    let (issues, issues_truncated) = issue_dtos(&data.issues);
    let mut p = ImportPreview {
        kind: "ANNUAL".to_string(),
        file_name: file_name.to_string(),
        total_rows: data.rows.len(),
        blank_rows: data.blank_rows,
        errors: count(&data.issues, Severity::Error),
        warnings: count(&data.issues, Severity::Warning),
        issues,
        issues_truncated,
        groups: data
            .group_counts()
            .into_iter()
            .map(|(name, n)| GroupCount { name, count: n as i64 })
            .collect(),
        ..Default::default()
    };

    let Some(year) = year_arg.or(data.year) else {
        p.blocked = Some(
            "Không xác định được năm của kế hoạch (file không có ô \"Năm\"). Hãy chọn năm ở bước 1.".to_string(),
        );
        return Ok(p);
    };
    p.year = year;
    p.year_from_file = year_arg.is_none();

    match import_annual(pool, &data, year, file_name, Some(actor), false).await {
        Ok(o) => {
            p.new_groups = o.groups_created as i64;
            p.new_devices = o.equipment_inserted;
            p.existing_devices = o.equipment_skipped;
            p.plans_to_create = o.plans_created;
            p.plans_existing = o.plans_skipped;
            p.months_to_create = o.plan_months_created;
        }
        Err(ImportError::Blocked(m)) => p.blocked = Some(m),
        Err(ImportError::Db(e)) => return Err(e),
    }
    Ok(p)
}

async fn preview_weekly(
    pool: &PgPool,
    actor: Uuid,
    year_arg: Option<i32>,
    file_name: &str,
    text: &str,
) -> Result<ImportPreview, sqlx::Error> {
    let Some(year) = year_arg else {
        return Ok(ImportPreview::blocked(
            "WEEKLY",
            "Lịch tuần cần biết năm ISO của các cột \"TUẦN n\" (file không ghi năm). Hãy chọn năm ở bước 1.",
        ));
    };
    let weekly = match parse_weekly(text.as_bytes(), year) {
        Ok(w) => w,
        Err(m) => return Ok(ImportPreview::blocked("WEEKLY", m)),
    };
    let reference = load_reference(pool).await?;
    let recon = reconcile(&reference, &weekly);

    let mut all_issues: Vec<Issue> = weekly.issues.clone();
    all_issues.extend(recon.issues.iter().cloned());
    let (issues, issues_truncated) = issue_dtos(&all_issues);

    let remaps: Vec<RemapDto> = recon
        .matches
        .iter()
        .filter_map(|m| match &m.status {
            MatchStatus::Remapped { to_code } => {
                let row = &weekly.rows[m.row_index];
                Some(RemapDto {
                    line: row.line,
                    csv_id: row.code.clone(),
                    mapped_to: to_code.clone(),
                    name: row.name.clone(),
                })
            }
            _ => None,
        })
        .collect();

    let weeks: Vec<WeekPreview> = weekly
        .week_starts
        .iter()
        .map(|(week, start)| {
            let end = start.checked_add_signed(chrono::Duration::days(6)).unwrap_or(*start);
            WeekPreview {
                week: *week as i16,
                range: format!("{} – {}", start.format("%d/%m"), end.format("%d/%m")),
                devices: weekly.rows.iter().filter(|r| r.weeks.contains(week)).count(),
            }
        })
        .collect();

    let mut p = ImportPreview {
        kind: "WEEKLY".to_string(),
        file_name: file_name.to_string(),
        year,
        year_from_file: false,
        total_rows: weekly.rows.len(),
        blank_rows: weekly.blank_rows,
        errors: count(&all_issues, Severity::Error),
        warnings: count(&all_issues, Severity::Warning),
        issues,
        issues_truncated,
        weeks,
        remaps,
        ..Default::default()
    };

    // Chạy thử với accept_remap = true để biết số lượng; việc đồng ý ghép lại do người dùng quyết định ở bước xác nhận
    match import_weekly(pool, &weekly, &recon, file_name, Some(actor), true, false).await {
        Ok(o) => {
            p.schedules_to_add = o.inserted as i64;
            p.schedules_existing = o.skipped as i64;
        }
        Err(ImportError::Blocked(m)) => p.blocked = Some(m),
        Err(ImportError::Db(e)) => return Err(e),
    }
    Ok(p)
}

/// Nhập thật. Đọc và kiểm tra lại file từ đầu; trả về thông báo thành công.
pub async fn commit(
    pool: &PgPool,
    actor: Uuid,
    kind: Kind,
    year_arg: Option<i32>,
    file_name: &str,
    text: &str,
    accept_remap: bool,
) -> Result<String, ImportError> {
    let file_name = sanitize_file_name(file_name);
    if text.len() > MAX_IMPORT_BYTES {
        return Err(ImportError::Blocked(format!(
            "File quá lớn (tối đa {} KB).",
            MAX_IMPORT_BYTES / 1000
        )));
    }

    match kind {
        Kind::Annual => {
            let data = parse_annual(text.as_bytes()).map_err(ImportError::Blocked)?;
            let year = year_arg.or(data.year).ok_or_else(|| {
                ImportError::Blocked("Không xác định được năm của kế hoạch. Hãy chọn năm ở bước 1.".to_string())
            })?;
            let o = import_annual(pool, &data, year, &file_name, Some(actor), true).await?;
            Ok(format!(
                "Đã nhập kế hoạch năm {year}: thêm {} thiết bị, tạo {} kế hoạch ({} lượt bảo trì); \
                 {} thiết bị và {} kế hoạch đã có được giữ nguyên",
                o.equipment_inserted, o.plans_created, o.plan_months_created, o.equipment_skipped, o.plans_skipped
            ))
        }
        Kind::Weekly => {
            let year = year_arg.ok_or_else(|| {
                ImportError::Blocked("Lịch tuần cần biết năm ISO. Hãy chọn năm ở bước 1.".to_string())
            })?;
            let weekly = parse_weekly(text.as_bytes(), year).map_err(ImportError::Blocked)?;
            let reference = load_reference(pool).await?;
            let recon = reconcile(&reference, &weekly);
            let o = import_weekly(pool, &weekly, &recon, &file_name, Some(actor), accept_remap, true).await?;
            Ok(format!(
                "Đã nhập lịch tuần ISO năm {year}: thêm {} lịch, {} lịch đã có được giữ nguyên ({} dòng ghép theo tên)",
                o.inserted, o.skipped, o.remapped_rows
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_and_years() {
        assert_eq!(parse_kind("ANNUAL"), Some(Kind::Annual));
        assert_eq!(parse_kind("WEEKLY"), Some(Kind::Weekly));
        assert_eq!(parse_kind("khác"), None);

        assert_eq!(parse_year_arg(""), Ok(None));
        assert_eq!(parse_year_arg(" 2027 "), Ok(Some(2027)));
        assert!(parse_year_arg("1999").is_err());
        assert!(parse_year_arg("abc").is_err());
    }

    #[test]
    fn file_names_are_sanitized() {
        assert_eq!(sanitize_file_name("KẾ HOẠCH.csv"), "KẾ HOẠCH.csv");
        assert_eq!(sanitize_file_name("../../etc/passwd"), "....etcpasswd");
        assert_eq!(sanitize_file_name("a\nb\u{7}.csv"), "ab.csv");
        assert_eq!(sanitize_file_name("   "), "file.csv");
        assert_eq!(sanitize_file_name(&"x".repeat(300)).chars().count(), 200);
    }

    #[test]
    fn issues_are_ordered_and_capped() {
        let issues = vec![
            Issue::warning(5, "w5"),
            Issue::error(9, "e9"),
            Issue::info(1, "i1"),
            Issue::error(2, "e2"),
            Issue::warning(3, "w3"),
        ];
        let (dtos, truncated) = issue_dtos(&issues);
        assert!(!truncated);
        let order: Vec<&str> = dtos.iter().map(|d| d.message.as_str()).collect();
        assert_eq!(order, vec!["e2", "e9", "w3", "w5", "i1"]); // lỗi trước, rồi cảnh báo, rồi ghi chú
        assert_eq!(dtos[0].severity, "ERROR");

        let many: Vec<Issue> = (0..250).map(|i| Issue::warning(i, "x")).collect();
        let (capped, truncated) = issue_dtos(&many);
        assert_eq!(capped.len(), 200);
        assert!(truncated);
    }
}