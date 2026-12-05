use axum::extract::Request;
use axum::middleware::Next;
use axum::response::{IntoResponse, Redirect, Response};

use super::{http, session};
use crate::server::db;

fn is_public(path: &str) -> bool {
    path == "/login"
        || path == "/healthz"
        || path == "/favicon.ico"
        || path == "/event-visual.css"
        || path.starts_with("/pkg/")
        || path.starts_with("/api/")
}

/// Chặn mọi trang nếu chưa đăng nhập. Tài khoản còn mật khẩu tạm chỉ được vào /change-password.
pub async fn require_login(request: Request, next: Next) -> Response {
    let path = request.uri().path().to_string();
    if is_public(&path) {
        return next.run(request).await;
    }

    let token = http::session_token(request.headers());
    let user = match token {
        Some(token) => match session::lookup(db::pool(), &token).await {
            Ok(user) => user,
            Err(e) => {
                eprintln!("Lỗi kiểm tra phiên đăng nhập: {e}");
                None
            }
        },
        None => None,
    };

    match user {
        None => Redirect::to("/login").into_response(),
        Some(u) if u.must_change_password && path != "/change-password" => {
            Redirect::to("/change-password").into_response()
        }
        Some(_) => next.run(request).await,
    }
}

#[cfg(test)]
mod tests {
    use super::is_public;

    #[test]
    fn only_login_assets_and_server_functions_are_public() {
        for path in [
            "/login",
            "/favicon.ico",
            "/event-visual.css",
            "/pkg/maintenance_dashboard.css",
            "/pkg/app.wasm",
            "/api/login12345",
            "/healthz",
        ] {
            assert!(is_public(path), "{path} phải công khai");
        }
        for path in [
            "/",
            "/dashboard",
            "/equipment/A0001",
            "/export/equipment",
            "/import-export",
            "/settings",
            "/events",
            "/events/admin",
            "/events/banquet",
            "/events/123",
            "/maintenance/annual",
            "/pkg",
            "/pkgx/a",
            "/loginx",
            "/login/extra",
            "/api",
            "/healthz/x",
            "/health",
        ] {
            assert!(!is_public(path), "{path} KHÔNG được công khai");
        }
    }
}