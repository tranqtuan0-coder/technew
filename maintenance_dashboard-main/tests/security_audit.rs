#![cfg(feature = "ssr")]

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

/// Tự kiểm tra bên trong hàm (đăng nhập, đăng xuất, đổi mật khẩu, thông tin người dùng hiện tại).
const SELF_CHECKED: &[&str] = &["current_user", "login", "logout", "change_password"];

/// Mọi người dùng đã đăng nhập (kể cả Viewer): chỉ ĐỌC dữ liệu.
const USER: &[&str] = &[
    "list_equipment",
    "equipment_filter_options",
    "get_equipment_detail",
    "list_annual_plan",
    "preview_copy_plan",
    "current_month",
    "list_monthly_grid",
    "month_calendar",
    "reconcile_month",
    "dashboard_data",
    "list_executions",
];

/// Editor và Admin: GHI dữ liệu bảo trì.
const EDITOR: &[&str] = &[
    "create_equipment",
    "update_equipment",
    "hide_equipment",
    "save_annual_plan",
    "copy_annual_plan",
    "save_monthly_schedule",
    "list_assignees",
    "save_execution",
    "bulk_update_execution",
];

/// Chỉ Admin: người dùng, nhập dữ liệu, nhật ký.
const ADMIN: &[&str] = &[
    "preview_import",
    "commit_import",
    "list_imports",
    "list_accounts",
    "create_account",
    "update_account",
    "set_account_active",
    "reset_account_password",
    "list_audit_actors",
    "list_audit_log",
    "list_export_log",
    "unlock_account_login",
    "list_login_log",
];

struct ServerFn {
    name: String,
    file: String,
    body: String,
}

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Tìm mọi hàm `#[server]` trong src/api. Thân hàm kết thúc ở dòng chỉ có một dấu `}` sát lề trái.
fn read_server_functions() -> Vec<ServerFn> {
    let dir = manifest_dir().join("src").join("api");
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("Không mở được {}: {e}", dir.display()))
        .flatten()
        .map(|entry| entry.path())
        .filter(|p| p.extension().map(|e| e == "rs").unwrap_or(false))
        .collect();
    files.sort();

    let mut found = Vec::new();
    for path in files {
        let text = fs::read_to_string(&path).expect("không đọc được file");
        let lines: Vec<&str> = text.lines().collect();
        let mut i = 0;
        while i < lines.len() {
            if lines[i].trim_start().starts_with("#[server") {
                let mut j = i + 1;
                while j < lines.len() && !lines[j].contains("pub async fn ") {
                    j += 1;
                }
                assert!(j < lines.len(), "Không tìm thấy hàm sau #[server] ở {}", path.display());
                let name = lines[j]
                    .split("pub async fn ")
                    .nth(1)
                    .and_then(|rest| rest.split('(').next())
                    .expect("không đọc được tên hàm")
                    .trim()
                    .to_string();
                let mut k = j;
                while k < lines.len() && lines[k] != "}" {
                    k += 1;
                }
                found.push(ServerFn {
                    name,
                    file: path.file_name().unwrap().to_string_lossy().to_string(),
                    body: lines[j..=k.min(lines.len() - 1)].join("\n"),
                });
                i = k;
            }
            i += 1;
        }
    }
    found
}

#[test]
fn every_server_function_is_classified_and_guarded() {
    let found = read_server_functions();

    let classified: Vec<&str> = SELF_CHECKED
        .iter()
        .chain(USER)
        .chain(EDITOR)
        .chain(ADMIN)
        .copied()
        .collect();
    let expected: BTreeSet<&str> = classified.iter().copied().collect();
    assert_eq!(expected.len(), classified.len(), "Một hàm bị xếp vào hai mức quyền");

    let names: BTreeSet<&str> = found.iter().map(|f| f.name.as_str()).collect();
    let unclassified: Vec<&&str> = names.difference(&expected).collect();
    assert!(
        unclassified.is_empty(),
        "Hàm server CHƯA được phân loại quyền: {unclassified:?}. Hãy gọi require_user/require_editor/require_admin \
         ở dòng đầu hàm, rồi thêm tên hàm vào đúng danh sách trong tests/security_audit.rs"
    );
    let missing: Vec<&&str> = expected.difference(&names).collect();
    assert!(missing.is_empty(), "Danh sách có hàm không còn tồn tại (đổi tên?): {missing:?}");

    for f in &found {
        let name = f.name.as_str();
        let guard = if ADMIN.contains(&name) {
            Some("require_admin().await")
        } else if EDITOR.contains(&name) {
            Some("require_editor().await")
        } else if USER.contains(&name) {
            Some("require_user().await")
        } else {
            None
        };
        if let Some(guard) = guard {
            assert!(
                f.body.contains(guard),
                "Hàm `{name}` trong {} PHẢI gọi `{guard}` (mức quyền đã khai báo)",
                f.file
            );
        }
    }

    // Các hàm tự kiểm tra: đảm bảo những lớp bảo vệ quan trọng không bị lỡ tay gỡ mất
    let body_of = |name: &str| found.iter().find(|f| f.name == name).map(|f| f.body.as_str()).unwrap_or("");
    assert!(body_of("login").contains("throttle::check"), "login phải kiểm tra khóa tạm");
    assert!(body_of("login").contains("throttle::record"), "login phải ghi lần thử");
    assert!(
        body_of("change_password").contains("throttle::check"),
        "change_password phải giới hạn số lần sai"
    );
    assert!(body_of("change_password").contains("session::lookup"), "change_password phải kiểm tra phiên");
    assert!(body_of("current_user").contains("session::lookup"), "current_user phải kiểm tra phiên");

    println!("Đã kiểm tra {} hàm server", found.len());
}

#[test]
fn main_layers_are_in_the_right_order() {
    let main = fs::read_to_string(manifest_dir().join("src").join("main.rs")).expect("không đọc được main.rs");

    let login_layer = main
        .find(".layer(middleware::from_fn(require_login))")
        .expect("main.rs thiếu lớp require_login");
    let security_layer = main
        .find(".layer(middleware::from_fn(security_layer))")
        .expect("main.rs thiếu lớp security_layer");
    assert!(security_layer > login_layer, "security_layer phải là lớp NGOÀI CÙNG (đặt sau require_login)");

    // Mọi route đều phải được khai báo TRƯỚC lớp đăng nhập, nếu không sẽ không được bảo vệ
    for marker in [".route(", ".route_service(", ".nest_service(", ".leptos_routes(", ".fallback("] {
        if let Some(last) = main.rfind(marker) {
            assert!(last < login_layer, "`{marker}` nằm SAU lớp require_login nên không được bảo vệ");
        }
    }
    assert!(
        main.contains("into_make_service_with_connect_info"),
        "main.rs phải bật ConnectInfo để biết địa chỉ IP"
    );
}

#[test]
fn secrets_and_data_are_git_ignored() {
    let ignore = fs::read_to_string(manifest_dir().join(".gitignore")).expect("không đọc được .gitignore");
    let lines: Vec<&str> = ignore.lines().map(str::trim).collect();
    for needed in [".env", "data/"] {
        assert!(lines.contains(&needed), ".gitignore phải có dòng `{needed}`");
    }
}