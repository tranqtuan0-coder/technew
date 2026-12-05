use std::path::PathBuf;

use maintenance_dashboard::server::db;
use maintenance_dashboard::server::import::annual::parse_annual;
use maintenance_dashboard::server::import::report::Issue;
use maintenance_dashboard::server::import::text::key;
use maintenance_dashboard::server::import::weekly::{parse_weekly, reconcile, MatchStatus};
use maintenance_dashboard::server::import::writer::{import_annual, import_weekly};

const USAGE: &str = "\
Cách dùng:
  cargo run --features ssr --example import -- annual  [--year 2027] [--commit]
  cargo run --features ssr --example import -- weekly  --year 2026 [--accept-remap] [--commit]
  cargo run --features ssr --example import -- verify

Mặc định là CHẠY THỬ (không ghi gì). Thêm --commit để ghi thật.
File CSV được tìm tự động trong thư mục data.";

#[tokio::main]
async fn main() {
    if let Err(e) = run().await {
        eprintln!("\nLỖI: {e}");
        std::process::exit(1);
    }
}

fn flag_value(args: &[String], flag: &str) -> Option<String> {
    let pos = args.iter().position(|a| a == flag)?;
    args.get(pos + 1).cloned()
}

fn find_csv(parts: &[&str]) -> Result<PathBuf, String> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
    let entries = std::fs::read_dir(&dir)
        .map_err(|e| format!("Không mở được thư mục {}: {e}", dir.display()))?;
    for entry in entries.flatten() {
        let name = key(&entry.file_name().to_string_lossy());
        if name.ends_with(".CSV") && parts.iter().all(|p| name.contains(p)) {
            return Ok(entry.path());
        }
    }
    Err(format!("Không tìm thấy file CSV có tên chứa {parts:?} trong {}", dir.display()))
}

fn file_name(path: &PathBuf) -> String {
    path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

fn print_issues(issues: &[Issue]) {
    for i in issues {
        println!("  [{:?}] dòng {}: {}", i.severity, i.line, i.message);
    }
}

fn mode_banner(committed: bool) {
    if committed {
        println!("\n>>> ĐÃ GHI vào database.");
    } else {
        println!(
            "\n>>> CHẠY THỬ: mọi bước đã được thực thi rồi hoàn tác, chưa có gì được ghi.\n    Thêm --commit để ghi thật."
        );
    }
}

async fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = args.first().map(String::as_str).unwrap_or("");
    let commit = args.iter().any(|a| a == "--commit");
    let accept_remap = args.iter().any(|a| a == "--accept-remap");
    let year_arg = match flag_value(&args, "--year") {
        Some(v) => Some(v.parse::<i32>().map_err(|_| format!("--year phải là một số, nhận được \"{v}\""))?),
        None => None,
    };

    if !["annual", "weekly", "verify"].contains(&command) {
        return Err(format!("Thiếu hoặc sai lệnh.\n\n{USAGE}"));
    }

    dotenvy::dotenv().ok();
    println!("Đang kết nối database (lần đầu có thể mất vài giây)...");
    let pool = db::connect().await.map_err(|e| format!("Không kết nối được database: {e}"))?;

    match command {
        "annual" => {
            let path = find_csv(&["HOẠCH", "NĂM"])?;
            let data = parse_annual(&std::fs::read(&path).map_err(|e| e.to_string())?)?;
            let year = year_arg
                .or(data.year)
                .ok_or("Không xác định được năm của kế hoạch. Hãy thêm --year <năm>")?;

            println!("\nFile: {} | năm kế hoạch: {year}", file_name(&path));
            println!("Thiết bị trong file: {} | dòng trống: {}", data.rows.len(), data.blank_rows);
            print_issues(&data.issues);

            let out = import_annual(&pool, &data, year, &file_name(&path), None, commit)
                .await
                .map_err(|e| e.to_string())?;

            println!("\n--- Kết quả ---");
            println!("Nhóm thiết bị tạo mới : {}", out.groups_created);
            println!("Thiết bị thêm mới     : {} (bỏ qua vì đã có: {})", out.equipment_inserted, out.equipment_skipped);
            println!("Kế hoạch năm tạo mới  : {} (bỏ qua vì đã có: {})", out.plans_created, out.plans_skipped);
            println!("Tháng có kế hoạch     : {}", out.plan_months_created);
            println!("Mã nhật ký import     : {}", out.import_log_id);
            mode_banner(out.committed);
        }

        "weekly" => {
            let year = year_arg.ok_or(
                "Lịch tuần cần biết năm ISO. Hãy thêm --year <năm> (ví dụ --year 2026)",
            )?;
            let annual_path = find_csv(&["HOẠCH", "NĂM"])?;
            let weekly_path = find_csv(&["LỊCH", "THÁNG"])?;
            let annual = parse_annual(&std::fs::read(&annual_path).map_err(|e| e.to_string())?)?;
            let weekly = parse_weekly(&std::fs::read(&weekly_path).map_err(|e| e.to_string())?, year)?;
            let recon = reconcile(&annual, &weekly);

            println!("\nFile: {} | năm ISO: {year}", file_name(&weekly_path));
            for (week, start) in &weekly.week_starts {
                println!("  Tuần {week}: bắt đầu thứ Hai {start}");
            }
            println!("Dòng lịch tháng: {}", weekly.rows.len());
            for m in &recon.matches {
                if let MatchStatus::Remapped { to_code } = &m.status {
                    let r = &weekly.rows[m.row_index];
                    println!("  Ghép lại: dòng {} {} -> {to_code}", r.line, r.code);
                }
            }
            let errors: Vec<Issue> = weekly
                .issues
                .iter()
                .chain(recon.issues.iter())
                .filter(|i| matches!(i.severity, maintenance_dashboard::server::import::report::Severity::Error))
                .cloned()
                .collect();
            print_issues(&errors);

            let out = import_weekly(&pool, &weekly, &recon, &file_name(&weekly_path), None, accept_remap, commit)
                .await
                .map_err(|e| e.to_string())?;

            println!("\n--- Kết quả ---");
            println!("Số cặp (thiết bị, tuần) trong file : {}", out.entries_total);
            println!("Lịch tuần thêm mới                  : {} (bỏ qua vì đã có: {})", out.inserted, out.skipped);
            println!("Số dòng được ghép lại theo tên      : {}", out.remapped_rows);
            println!("Mã nhật ký import                   : {}", out.import_log_id);
            mode_banner(out.committed);
        }

        _ => {
            println!("\n--- Số bản ghi trong database ---");
            let counts = [
                ("Nhóm thiết bị", "SELECT count(*) FROM equipment_groups"),
                ("Thiết bị (chưa ẩn)", "SELECT count(*) FROM equipment WHERE deleted_at IS NULL"),
                ("Kế hoạch năm", "SELECT count(*) FROM maintenance_plans"),
                ("Tháng có kế hoạch", "SELECT count(*) FROM plan_months"),
                ("Lịch tuần", "SELECT count(*) FROM maintenance_schedules"),
                ("Lần thực hiện (execution)", "SELECT count(*) FROM maintenance_executions"),
                ("Nhật ký import", "SELECT count(*) FROM import_logs"),
                ("Lịch sử thay đổi", "SELECT count(*) FROM maintenance_history"),
            ];
            for (label, sql) in counts {
                let n: i64 = sqlx::query_scalar(sql).fetch_one(&pool).await.map_err(|e| e.to_string())?;
                println!("{label:<28}: {n}");
            }

            println!("\n--- Thiết bị theo nhóm ---");
            let groups: Vec<(String, i64)> = sqlx::query_as(
                "SELECT g.name, count(*) FROM equipment e JOIN equipment_groups g ON g.id = e.group_id \
                 WHERE e.deleted_at IS NULL GROUP BY g.name ORDER BY g.name",
            )
            .fetch_all(&pool)
            .await
            .map_err(|e| e.to_string())?;
            for (name, n) in groups {
                println!("  {name}: {n}");
            }

            println!("\n--- Tuần trong lịch tuần ---");
            let weeks: Vec<(i32, i16, chrono::NaiveDate, i64)> = sqlx::query_as(
                "SELECT week_year, iso_week, week_start, count(*) FROM maintenance_schedules \
                 GROUP BY week_year, iso_week, week_start ORDER BY week_year, iso_week",
            )
            .fetch_all(&pool)
            .await
            .map_err(|e| e.to_string())?;
            for (y, w, start, n) in weeks {
                println!("  {y} tuần {w} (từ {start}): {n} thiết bị");
            }
        }
    }
    Ok(())
}