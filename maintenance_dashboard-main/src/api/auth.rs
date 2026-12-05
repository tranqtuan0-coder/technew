use leptos::prelude::*;
use serde::{Deserialize, Serialize};

/// Thông tin người dùng hiện tại gửi xuống trình duyệt (không có mật khẩu hay mã băm).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CurrentUser {
    pub username: String,
    pub full_name: String,
    pub role: String,
    pub must_change_password: bool,
}

fn first_upper(word: &str) -> String {
    word.chars()
        .next()
        .map(|c| c.to_uppercase().collect::<String>())
        .unwrap_or_default()
}

impl CurrentUser {
    pub fn role_label(&self) -> &'static str {
        match self.role.as_str() {
            "ADMIN" => "Quản trị viên",
            "EDITOR" => "Biên tập viên",
            _ => "Chỉ xem",
        }
    }
        /// Được sửa dữ liệu (Editor hoặc Admin)? Chỉ để ẩn/hiện nút; server vẫn kiểm tra quyền thật.
    pub fn can_edit(&self) -> bool {
        matches!(self.role.as_str(), "ADMIN" | "EDITOR")
    }
        /// Là quản trị viên? Chỉ để ẩn/hiện giao diện; server vẫn kiểm tra quyền thật.
    pub fn is_admin(&self) -> bool {
        self.role == "ADMIN"
    }
    /// Chữ cái đầu của họ và tên, dùng cho ảnh đại diện.
    pub fn initials(&self) -> String {
        let words: Vec<&str> = self.full_name.split_whitespace().collect();
        match (words.first(), words.last()) {
            (Some(first), Some(last)) if words.len() > 1 => {
                format!("{}{}", first_upper(first), first_upper(last))
            }
            (Some(first), _) => first_upper(first),
            _ => "?".to_string(),
        }
    }
}

/// Kết quả của đăng nhập và đổi mật khẩu. Lỗi nghiệp vụ (sai mật khẩu...) là kết quả
/// bình thường (`ok = false`), chỉ lỗi hệ thống mới là `Err`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AuthResponse {
    pub ok: bool,
    pub message: String,
    pub must_change_password: bool,
}

impl AuthResponse {
    pub fn success(must_change_password: bool) -> Self {
        Self { ok: true, message: String::new(), must_change_password }
    }

    pub fn failure(message: impl Into<String>) -> Self {
        Self { ok: false, message: message.into(), must_change_password: false }
    }
}

// ---------------------------------------------------------------------------
// Hàm trợ giúp chỉ chạy phía server
// ---------------------------------------------------------------------------

#[cfg(feature = "ssr")]
fn db_error(e: sqlx::Error) -> ServerFnError {
    eprintln!("Lỗi database: {e}");
    ServerFnError::new("Lỗi hệ thống, vui lòng thử lại sau.")
}

#[cfg(feature = "ssr")]
fn append_cookie(cookie: &str) -> Result<(), ServerFnError> {
    use axum::http::{header::SET_COOKIE, HeaderValue};

    let value = HeaderValue::from_str(cookie).map_err(|e| ServerFnError::new(e.to_string()))?;
    expect_context::<leptos_axum::ResponseOptions>().append_header(SET_COOKIE, value);
    Ok(())
}

#[cfg(feature = "ssr")]
async fn request_token() -> Result<Option<String>, ServerFnError> {
    let headers: axum::http::HeaderMap = leptos_axum::extract().await?;
    Ok(crate::server::auth::http::session_token(&headers))
}
/// Địa chỉ IP của yêu cầu hiện tại (xem `throttle::client_ip`). Không xác định được thì trả "unknown".
#[cfg(feature = "ssr")]
async fn request_ip() -> String {
    use axum::extract::ConnectInfo;
    use std::net::SocketAddr;

    let headers: axum::http::HeaderMap = leptos_axum::extract().await.unwrap_or_default();
    let peer = leptos_axum::extract::<ConnectInfo<SocketAddr>>()
        .await
        .ok()
        .map(|info| info.0.ip());
    crate::server::auth::throttle::client_ip(&headers, peer)
}
/// Dùng ở đầu mọi server function cần đăng nhập (Phase 5b trở đi).
/// Dùng ở đầu mọi server function cần đăng nhập.
#[cfg(feature = "ssr")]
pub async fn require_user() -> Result<crate::server::auth::users::AuthUser, ServerFnError> {
    use crate::server::auth::session;
    use crate::server::db;

    let token = request_token()
        .await?
        .ok_or_else(|| ServerFnError::new("Bạn chưa đăng nhập"))?;
    let user = session::lookup(db::pool(), &token)
        .await
        .map_err(db_error)?
        .ok_or_else(|| ServerFnError::new("Phiên đăng nhập đã hết hạn"))?;

    // Tài khoản còn mật khẩu tạm chưa được dùng dữ liệu
    if user.must_change_password {
        return Err(ServerFnError::new("Hãy đổi mật khẩu tạm trước khi tiếp tục"));
    }
    Ok(user)
}
/// Dùng ở đầu mọi server function ghi dữ liệu: yêu cầu vai trò Editor hoặc Admin.
#[cfg(feature = "ssr")]
pub async fn require_editor() -> Result<crate::server::auth::users::AuthUser, ServerFnError> {
    let user = require_user().await?;
    if !user.role.can_edit() {
        return Err(ServerFnError::new("Bạn không có quyền thực hiện thao tác này"));
    }
    Ok(user)
}
/// Dùng ở đầu mọi server function chỉ dành cho quản trị viên.
#[cfg(feature = "ssr")]
pub async fn require_admin() -> Result<crate::server::auth::users::AuthUser, ServerFnError> {
    let user = require_user().await?;
    if !user.role.is_admin() {
        return Err(ServerFnError::new("Chỉ quản trị viên được thực hiện thao tác này"));
    }
    Ok(user)
}
// ---------------------------------------------------------------------------
// Các server function: giao diện gọi như hàm bình thường, thân hàm chỉ chạy trên server
// ---------------------------------------------------------------------------

#[server(name = GetCurrentUser)]
pub async fn current_user() -> Result<Option<CurrentUser>, ServerFnError> {
    use crate::server::auth::session;
    use crate::server::db;

    let Some(token) = request_token().await? else {
        return Ok(None);
    };
    let user = session::lookup(db::pool(), &token).await.map_err(db_error)?;
    Ok(user.map(|u| CurrentUser {
        username: u.username,
        full_name: u.full_name,
        role: u.role.as_str().to_string(),
        must_change_password: u.must_change_password,
    }))
}

#[server]
pub async fn login(username: String, password: String) -> Result<AuthResponse, ServerFnError> {
    use crate::server::auth::throttle::{self, Decision};
    use crate::server::auth::{http, session, users};
    use crate::server::db;

    let pool = db::pool();
    let attempted = throttle::normalize_username(&username);
    let ip = request_ip().await;

    // 1. Đang bị khóa tạm thì không kiểm tra mật khẩu (và không ghi thêm lần thử, để không kéo dài khóa).
    //    Khóa tính theo tên được gõ, kể cả tên không tồn tại, nên không lộ tài khoản nào có thật.
    if let Decision::Locked { minutes } = throttle::check(pool, &attempted, &ip).await.map_err(db_error)? {
        return Ok(AuthResponse::failure(throttle::locked_message(minutes)));
    }

    // 2. Chuỗi quá dài chắc chắn là sai: không tốn công băm
    let user = if username.len() > throttle::MAX_USERNAME_BYTES || password.len() > throttle::MAX_PASSWORD_BYTES {
        None
    } else {
        users::authenticate(pool, &username, &password).await.map_err(db_error)?
    };

    let Some(user) = user else {
        throttle::record(pool, &attempted, &ip, false).await.map_err(db_error)?;
        // Cố ý dùng cùng một thông báo cho sai tên và sai mật khẩu
        return Ok(AuthResponse::failure("Sai tên đăng nhập hoặc mật khẩu."));
    };
    throttle::record(pool, &attempted, &ip, true).await.map_err(db_error)?;

    let token = session::create(pool, user.id).await.map_err(db_error)?;
    sqlx::query("UPDATE users SET last_login_at = now() WHERE id = $1")
        .bind(user.id)
        .execute(pool)
        .await
        .map_err(db_error)?;
    append_cookie(&http::session_cookie(&token))?;
    Ok(AuthResponse::success(user.must_change_password))
}

#[server]
pub async fn logout() -> Result<(), ServerFnError> {
    use crate::server::auth::{http, session};
    use crate::server::db;

    if let Some(token) = request_token().await? {
        session::delete(db::pool(), &token).await.map_err(db_error)?;
    }
    append_cookie(&http::clear_cookie())?;
    Ok(())
}

#[server]
pub async fn change_password(
    current_password: String,
    new_password: String,
    confirm_password: String,
) -> Result<AuthResponse, ServerFnError> {
    use crate::server::auth::password::validate_new_password;
    use crate::server::auth::{http, session, throttle, users};
    use crate::server::db;

    let pool = db::pool();
    let Some(token) = request_token().await? else {
        return Ok(AuthResponse::failure("Phiên đăng nhập đã hết hạn, hãy đăng nhập lại."));
    };
    let Some(user) = session::lookup(pool, &token).await.map_err(db_error)? else {
        return Ok(AuthResponse::failure("Phiên đăng nhập đã hết hạn, hãy đăng nhập lại."));
    };

    if new_password != confirm_password {
        return Ok(AuthResponse::failure("Mật khẩu xác nhận không khớp."));
    }
    if new_password == current_password {
        return Ok(AuthResponse::failure("Mật khẩu mới phải khác mật khẩu hiện tại."));
    }
    let ip = request_ip().await;
    if let throttle::Decision::Locked { minutes } =
        throttle::check(pool, &user.username, &ip).await.map_err(db_error)?
    {
        return Ok(AuthResponse::failure(throttle::locked_message(minutes)));
    }
    let valid = current_password.len() <= throttle::MAX_PASSWORD_BYTES
        && users::authenticate(pool, &user.username, &current_password)
            .await
            .map_err(db_error)?
            .is_some();
    if !valid {
        throttle::record(pool, &user.username, &ip, false).await.map_err(db_error)?;
        return Ok(AuthResponse::failure("Mật khẩu hiện tại không đúng."));
    }
    if let Err(message) = validate_new_password(&new_password, &user.username) {
        return Ok(AuthResponse::failure(message));
    }

    match users::set_password(
        pool,
        Some(user.id),
        user.id,
        &new_password,
        false,
        "Người dùng tự đổi mật khẩu",
    )
    .await
    {
        Ok(()) => {}
        Err(users::UserError::Db(e)) => return Err(db_error(e)),
        Err(e) => return Ok(AuthResponse::failure(e.to_string())),
    }

    // Đổi mật khẩu đã đăng xuất mọi thiết bị, nên cấp phiên mới cho thiết bị đang dùng
    let new_token = session::create(pool, user.id).await.map_err(db_error)?;
    append_cookie(&http::session_cookie(&new_token))?;
    Ok(AuthResponse::success(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(full_name: &str, role: &str) -> CurrentUser {
        CurrentUser {
            username: "x".into(),
            full_name: full_name.into(),
            role: role.into(),
            must_change_password: false,
        }
    }

    #[test]
    fn initials_from_vietnamese_names() {
        assert_eq!(user("Nguyễn Văn An", "VIEWER").initials(), "NA");
        assert_eq!(user("đỗ  minh", "VIEWER").initials(), "ĐM");
        assert_eq!(user("Admin", "VIEWER").initials(), "A");
        assert_eq!(user("", "VIEWER").initials(), "?");
    }

    #[test]
    fn role_labels() {
        assert_eq!(user("A", "ADMIN").role_label(), "Quản trị viên");
        assert_eq!(user("A", "EDITOR").role_label(), "Biên tập viên");
        assert_eq!(user("A", "VIEWER").role_label(), "Chỉ xem");
    }
}