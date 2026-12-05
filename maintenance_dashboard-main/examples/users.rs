use std::path::PathBuf;

use maintenance_dashboard::server::auth::users::{
    create_user, find_user_id, list_users, set_password, Role, UserError,
};
use maintenance_dashboard::server::auth::password::generate_temp_password;
use maintenance_dashboard::server::db;
use maintenance_dashboard::server::import::csv_util::{cell, is_blank, read_rows};
use maintenance_dashboard::server::import::text::{clean, key};
use maintenance_dashboard::server::auth::throttle;
const USAGE: &str = "\
Cách dùng:
  cargo run --features ssr --example users -- create --username <tên> --name \"<họ tên>\" --role <ADMIN|EDITOR|VIEWER>
  cargo run --features ssr --example users -- bulk      (đọc data/users.csv, ghi data/mat_khau_tam.csv)
  cargo run --features ssr --example users -- reset --username <tên>
  cargo run --features ssr --example users -- list
  cargo run --features ssr --example users -- unlock --username <tên>   (mở khóa đăng nhập tạm thời)";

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

fn data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")
}

async fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = args.first().map(String::as_str).unwrap_or("");

    dotenvy::dotenv().ok();
    if !["create", "bulk", "reset", "list","unlock"].contains(&command) {
        return Err(format!("Thiếu hoặc sai lệnh.\n\n{USAGE}"));
    }
    let pool = db::connect().await.map_err(|e| format!("Không kết nối được database: {e}"))?;

    match command {
        "create" => {
            let username = flag_value(&args, "--username").ok_or("Thiếu --username")?;
            let name = flag_value(&args, "--name").ok_or("Thiếu --name")?;
            let role_text = flag_value(&args, "--role").ok_or("Thiếu --role")?;
            let role = Role::parse(&role_text).ok_or("--role phải là ADMIN, EDITOR hoặc VIEWER")?;

            let temp = create_user(&pool, None, &username, &name, role)
                .await
                .map_err(|e| e.to_string())?;
            println!("\nĐã tạo tài khoản.");
            println!("  Tên đăng nhập : {}", username.trim().to_lowercase());
            println!("  Vai trò       : {}", role.as_str());
            println!("  Mật khẩu tạm  : {temp}");
            println!("\nMật khẩu này chỉ hiện MỘT LẦN. Người dùng phải đổi ở lần đăng nhập đầu tiên.");
        }

        "reset" => {
            let username = flag_value(&args, "--username").ok_or("Thiếu --username")?;
            let id = find_user_id(&pool, &username)
                .await
                .map_err(|e| e.to_string())?
                .ok_or_else(|| format!("Không có tài khoản \"{username}\""))?;
            let temp = generate_temp_password();
            set_password(&pool, None, id, &temp, true, "Quản trị viên đặt lại mật khẩu")
                .await
                .map_err(|e| e.to_string())?;
            println!("\nĐã đặt lại mật khẩu cho {}.", username.trim().to_lowercase());
            println!("  Mật khẩu tạm mới: {temp}");
            println!("Mọi phiên đăng nhập cũ của tài khoản này đã bị đăng xuất.");
        }
        "unlock" => {
            let username = flag_value(&args, "--username").ok_or("Thiếu --username")?;
            let cleared = throttle::clear_failures(&pool, &username)
                .await
                .map_err(|e| e.to_string())?;
            println!(
                "\nĐã xóa {cleared} lần đăng nhập sai gần đây của {}. Tài khoản này đăng nhập lại được ngay.",
                username.trim().to_lowercase()
            );
        }
        "list" => {
            let users = list_users(&pool).await.map_err(|e| e.to_string())?;
            println!("\n{:<20} {:<28} {:<8} {:<12} {}", "Tên đăng nhập", "Họ tên", "Vai trò", "Chờ đổi MK", "Hoạt động");
            for u in &users {
                println!(
                    "{:<20} {:<28} {:<8} {:<12} {}",
                    u.username,
                    u.full_name,
                    u.role,
                    if u.must_change_password { "có" } else { "không" },
                    if u.is_active { "có" } else { "không" }
                );
            }
            println!("\nTổng: {} tài khoản", users.len());
        }

        _ => {
            let input = data_dir().join("users.csv");
            let bytes = std::fs::read(&input).map_err(|e| {
                format!("Không đọc được {}: {e}\nTạo file này với cột: username, ho_ten, vai_tro", input.display())
            })?;
            let rows = read_rows(&bytes)?;

            let mut results: Vec<(String, String, String, String)> = Vec::new();
            let mut failed = 0;
            for (i, row) in rows.iter().enumerate() {
                if is_blank(row) {
                    continue;
                }
                // Bỏ qua dòng tiêu đề
                if i == 0 && key(cell(row, 0)) == "USERNAME" {
                    continue;
                }
                let (username, name, role_text) = (clean(cell(row, 0)), clean(cell(row, 1)), clean(cell(row, 2)));
                let Some(role) = Role::parse(&role_text) else {
                    println!("  Dòng {}: vai trò \"{role_text}\" không hợp lệ, bỏ qua", i + 1);
                    failed += 1;
                    continue;
                };
                match create_user(&pool, None, &username, &name, role).await {
                    Ok(temp) => {
                        println!("  Đã tạo {username} ({})", role.as_str());
                        results.push((username, name, role.as_str().to_string(), temp));
                    }
                    Err(UserError::AlreadyExists(u)) => {
                        println!("  Bỏ qua {u}: đã tồn tại");
                    }
                    Err(e) => {
                        println!("  Dòng {}: {e}", i + 1);
                        failed += 1;
                    }
                }
            }

            if !results.is_empty() {
                let output = data_dir().join("mat_khau_tam.csv");
                let mut writer = csv::Writer::from_writer(vec![0xEF, 0xBB, 0xBF]); // BOM để Excel đọc đúng tiếng Việt
                writer.write_record(["username", "ho_ten", "vai_tro", "mat_khau_tam"]).map_err(|e| e.to_string())?;
                for (u, n, r, p) in &results {
                    writer.write_record([u, n, r, p]).map_err(|e| e.to_string())?;
                }
                let bytes = writer.into_inner().map_err(|e| e.to_string())?;
                std::fs::write(&output, bytes).map_err(|e| e.to_string())?;
                println!("\nĐã ghi mật khẩu tạm vào {}", output.display());
                println!("Gửi cho từng người rồi XÓA file này.");
            }
            println!("\nTạo mới: {} | lỗi: {failed}", results.len());
        }
    }
    Ok(())
}