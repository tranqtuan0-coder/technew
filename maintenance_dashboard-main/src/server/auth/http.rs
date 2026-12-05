use axum::http::{header, HeaderMap};

use super::session::SESSION_DAYS;

pub const COOKIE_NAME: &str = "md_session";

fn is_valid_token(token: &str) -> bool {
    token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Lấy chuỗi phiên từ header Cookie của yêu cầu.
pub fn session_token(headers: &HeaderMap) -> Option<String> {
    for value in headers.get_all(header::COOKIE) {
        let Ok(text) = value.to_str() else { continue };
        for part in text.split(';') {
            if let Some((name, val)) = part.trim().split_once('=') {
                if name == COOKIE_NAME && is_valid_token(val) {
                    return Some(val.to_string());
                }
            }
        }
    }
    None
}

/// Thêm cờ Secure khi chạy HTTPS thật (đặt COOKIE_SECURE=true trong môi trường deploy).
fn secure_flag() -> &'static str {
    match std::env::var("COOKIE_SECURE") {
        Ok(v) if v.eq_ignore_ascii_case("true") => "; Secure",
        _ => "",
    }
}

pub fn session_cookie(token: &str) -> String {
    format!(
        "{COOKIE_NAME}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={}{}",
        SESSION_DAYS * 86_400,
        secure_flag()
    )
}

pub fn clear_cookie() -> String {
    format!("{COOKIE_NAME}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0{}", secure_flag())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn headers(cookie: &str) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(header::COOKIE, HeaderValue::from_str(cookie).unwrap());
        h
    }

    #[test]
    fn finds_session_among_other_cookies() {
        let token = "a".repeat(64);
        let h = headers(&format!("theme=dark; {COOKIE_NAME}={token}; other=1"));
        assert_eq!(session_token(&h), Some(token));
    }

    #[test]
    fn rejects_malformed_tokens() {
        assert_eq!(session_token(&headers(&format!("{COOKIE_NAME}=abc"))), None);
        assert_eq!(session_token(&headers(&format!("{COOKIE_NAME}={}", "z".repeat(64)))), None);
        assert_eq!(session_token(&HeaderMap::new()), None);
    }

    #[test]
    fn cookie_is_http_only() {
        let c = session_cookie(&"a".repeat(64));
        assert!(c.contains("HttpOnly") && c.contains("SameSite=Lax") && c.contains("Path=/"));
        assert!(clear_cookie().contains("Max-Age=0"));
    }
}