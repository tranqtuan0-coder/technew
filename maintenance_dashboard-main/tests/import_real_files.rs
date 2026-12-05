#![cfg(feature = "ssr")]

use std::path::PathBuf;

use maintenance_dashboard::server::import::annual::parse_annual;
use maintenance_dashboard::server::import::report::{count, Severity};
use maintenance_dashboard::server::import::text::key;
use maintenance_dashboard::server::import::weekly::{parse_weekly, reconcile, MatchStatus};

/// Tìm file CSV trong thư mục `data` mà tên chứa tất cả các từ khóa (không phân biệt hoa thường).
fn read_csv(parts: &[&str]) -> Vec<u8> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
    let entries = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("Không mở được thư mục {}: {e}", dir.display()));
    for entry in entries.flatten() {
        let name = key(&entry.file_name().to_string_lossy());
        if name.ends_with(".CSV") && parts.iter().all(|p| name.contains(p)) {
            return std::fs::read(entry.path()).expect("không đọc được file");
        }
    }
    panic!("Không tìm thấy file CSV có tên chứa {parts:?} trong {}", dir.display());
}

#[test]
fn annual_file_matches_analysis() {
    let data = parse_annual(&read_csv(&["HOẠCH", "NĂM"])).expect("đọc file kế hoạch năm");

    let errors = count(&data.issues, Severity::Error);
    let warnings = count(&data.issues, Severity::Warning);
    let total_marks: usize = data.rows.iter().map(|r| r.months.len()).sum();

    println!("\n===== KẾ HOẠCH NĂM =====");
    println!(
        "Năm: {:?} | thiết bị: {} | dòng trống: {} | ô có X: {total_marks}",
        data.year,
        data.rows.len(),
        data.blank_rows
    );
    println!("Lỗi: {errors} | Cảnh báo: {warnings}");
    for (group, n) in data.group_counts() {
        println!("  {group}: {n}");
    }
    for issue in &data.issues {
        println!("  [{:?}] dòng {}: {}", issue.severity, issue.line, issue.message);
    }

    assert_eq!(data.year, Some(2027));
    assert_eq!(data.rows.len(), 494);
    assert_eq!(errors, 0);
    assert_eq!(total_marks, 1324);
    assert_eq!(data.group_counts().len(), 7);
}

#[test]
fn weekly_file_and_reconciliation() {
    let annual = parse_annual(&read_csv(&["HOẠCH", "NĂM"])).expect("đọc file kế hoạch năm");
    let weekly = parse_weekly(&read_csv(&["LỊCH", "THÁNG"]), 2026).expect("đọc file lịch tháng");

    let per_week: Vec<(u32, usize)> = weekly
        .week_starts
        .iter()
        .map(|(w, _)| (*w, weekly.rows.iter().filter(|r| r.weeks.contains(w)).count()))
        .collect();

    println!("\n===== LỊCH THÁNG (tuần ISO, năm {}) =====", weekly.year);
    for (w, start) in &weekly.week_starts {
        println!("  Tuần {w}: bắt đầu thứ Hai {start}");
    }
    println!("Dòng: {} | số thiết bị theo tuần: {per_week:?}", weekly.rows.len());

    let recon = reconcile(&annual, &weekly);
    let exact = recon.count(|s| *s == MatchStatus::Exact);
    let remapped = recon.count(|s| matches!(s, MatchStatus::Remapped { .. }));
    let unresolved = recon.count(|s| matches!(s, MatchStatus::Unresolved { .. }));
    println!("Ghép thẳng: {exact} | đề xuất ghép lại: {remapped} | chưa giải quyết: {unresolved}");

    println!("--- Các dòng ID/tên không khớp ---");
    for m in &recon.matches {
        if m.status != MatchStatus::Exact {
            let r = &weekly.rows[m.row_index];
            println!("  dòng {}: {} \"{}\" -> {:?}", r.line, r.code, r.name, m.status);
        }
    }
    println!("--- Cảnh báo và lỗi ---");
    for issue in weekly.issues.iter().chain(recon.issues.iter()) {
        println!("  [{:?}] dòng {}: {}", issue.severity, issue.line, issue.message);
    }

    assert_eq!(weekly.rows.len(), 40);
    assert_eq!(
        weekly.week_starts[0].1,
        chrono::NaiveDate::from_ymd_opt(2026, 9, 28).unwrap()
    );
    assert_eq!(per_week, vec![(40, 9), (41, 0), (42, 30), (43, 1), (44, 0)]);
    assert_eq!(exact + remapped + unresolved, 40);
    assert_eq!(remapped + unresolved, 21);
}