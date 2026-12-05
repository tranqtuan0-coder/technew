use crate::event_visual::api::UserInfo;
use axum::http::HeaderMap;
use leptos::prelude::ServerFnError;
use sqlx::PgPool;

fn map_user(user: crate::server::auth::users::AuthUser) -> UserInfo {
    UserInfo {
        username: user.username,
        is_admin: user.role.is_admin(),
    }
}

/// Đọc phiên đăng nhập chung của toàn ứng dụng (cookie md_session).
pub async fn current_user() -> Result<Option<UserInfo>, ServerFnError> {
    let headers: HeaderMap = leptos_axum::extract().await.map_err(super::internal)?;
    let Some(token) = crate::server::auth::http::session_token(&headers) else {
        return Ok(None);
    };
    let user = crate::server::auth::session::lookup(crate::server::db::pool(), &token)
        .await
        .map_err(super::internal)?;
    Ok(user.map(map_user))
}

pub async fn require_user() -> Result<UserInfo, ServerFnError> {
    let headers: HeaderMap = leptos_axum::extract().await.map_err(super::internal)?;
    let token = crate::server::auth::http::session_token(&headers)
        .ok_or_else(|| ServerFnError::new("Bạn chưa đăng nhập."))?;
    let user = crate::server::auth::session::lookup(crate::server::db::pool(), &token)
        .await
        .map_err(super::internal)?
        .ok_or_else(|| ServerFnError::new("Phiên đăng nhập đã hết hạn."))?;
    if user.must_change_password {
        return Err(ServerFnError::new("Hãy đổi mật khẩu tạm trước khi tiếp tục."));
    }
    Ok(map_user(user))
}

pub async fn require_admin() -> Result<UserInfo, ServerFnError> {
    let user = require_user().await?;
    if !user.is_admin {
        return Err(ServerFnError::new("Chỉ quản trị viên được thực hiện thao tác này."));
    }
    Ok(user)
}

/// Kiểm tra phiên cho endpoint tải PDF, dùng chung bảng sessions UUID.
pub async fn session_ok(_pool: &PgPool, headers: &HeaderMap) -> bool {
    let Some(token) = crate::server::auth::http::session_token(headers) else {
        return false;
    };
    crate::server::auth::session::lookup(crate::server::db::pool(), &token)
        .await
        .map(|u| u.is_some())
        .unwrap_or(false)
}
