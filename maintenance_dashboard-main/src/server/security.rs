use std::sync::OnceLock;

use axum::extract::Request;
use axum::http::{header, HeaderMap, HeaderName, HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CspMode {
    /// Không gửi chính sách nội dung.
    Off,
    /// Chỉ báo vi phạm trong Console của trình duyệt, không chặn gì (mặc định, để kiểm tra trước).
    ReportOnly,
    /// Chặn vi phạm.
    Enforce,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SecurityConfig {
    /// Gửi HSTS (chỉ khi chạy HTTPS thật: đặt COOKIE_SECURE=true).
    pub hsts: bool,
    pub csp: CspMode,
    /// Cho phép kết nối WebSocket của chế độ tự tải lại khi phát triển (tắt khi APP_ENV=production).
    pub dev_websocket: bool,
}

impl SecurityConfig {
    pub fn from_env() -> Self {
        let hsts = std::env::var("COOKIE_SECURE")
            .map(|v| v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        let production = std::env::var("APP_ENV")
            .map(|v| v.eq_ignore_ascii_case("production"))
            .unwrap_or(false);
        let csp = match std::env::var("CSP_MODE").unwrap_or_default().to_lowercase().as_str() {
            "off" => CspMode::Off,
            "enforce" => CspMode::Enforce,
            _ => CspMode::ReportOnly,
        };
        Self { hsts, csp, dev_websocket: !production }
    }
}

static CONFIG: OnceLock<SecurityConfig> = OnceLock::new();

/// Cấu hình đọc một lần từ biến môi trường (sau khi đã nạp file .env).
pub fn config() -> &'static SecurityConfig {
    CONFIG.get_or_init(SecurityConfig::from_env)
}

/// Chính sách nội dung: chỉ cho tải tài nguyên từ chính trang này, cấm nhúng khung, cấm <object>,
/// cấm đổi thẻ <base>, cấm gửi form ra ngoài.
/// Lưu ý: 'unsafe-inline' cho script là vì Leptos nhúng script khởi động trực tiếp vào trang.
pub fn csp_policy(dev_websocket: bool) -> String {
    let connect = if dev_websocket {
        "'self' ws://127.0.0.1:3001 ws://localhost:3001"
    } else {
        "'self'"
    };
    format!(
        "default-src 'self'; \
         script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'; \
         style-src 'self' 'unsafe-inline' https://fonts.googleapis.com; \
         img-src 'self' data:; \
         font-src 'self' https://fonts.gstatic.com; \
         connect-src {connect}; \
         object-src 'none'; \
         base-uri 'self'; \
         form-action 'self'; \
         frame-ancestors 'none'"
    )
}

/// File tĩnh dùng chung (JS, WASM, CSS): được phép lưu cache. Mọi thứ còn lại là riêng tư.
pub fn is_static_path(path: &str) -> bool {
    path.starts_with("/pkg/") || path == "/favicon.ico" || path == "/event-visual.css"
}

fn origin_host(origin: &str) -> Option<&str> {
    let rest = origin.split_once("://")?.1;
    Some(rest.split('/').next().unwrap_or(rest))
}

/// Yêu cầu GHI (không phải GET/HEAD/OPTIONS) có đến từ trang web khác không? (chống CSRF)
///
/// - Trình duyệt hiện đại luôn gửi `Sec-Fetch-Site`: chỉ chấp nhận `same-origin` và `none`.
/// - Nếu thiếu, so `Origin` với `Host` (hoặc `X-Forwarded-Host` khi chạy sau proxy).
/// - Công cụ dòng lệnh (curl...) không gửi các tiêu đề này và không mang cookie của trình duyệt, nên được cho qua.
pub fn is_cross_site(
    method: &Method,
    sec_fetch_site: Option<&str>,
    origin: Option<&str>,
    host: Option<&str>,
    forwarded_host: Option<&str>,
) -> bool {
    if *method == Method::GET || *method == Method::HEAD || *method == Method::OPTIONS {
        return false;
    }
    if let Some(site) = sec_fetch_site {
        return !(site == "same-origin" || site == "none");
    }
    match origin {
        None => false,
        Some(o) => match origin_host(o) {
            None => true, // "null" và các giá trị lạ
            Some(oh) => {
                let same = |h: Option<&str>| h.map(|h| h.eq_ignore_ascii_case(oh)).unwrap_or(false);
                !(same(host) || same(forwarded_host))
            }
        },
    }
}

fn set(headers: &mut HeaderMap, name: &'static str, value: &str) {
    if let Ok(v) = HeaderValue::from_str(value) {
        headers.insert(HeaderName::from_static(name), v);
    }
}

pub fn apply_headers(headers: &mut HeaderMap, cfg: &SecurityConfig, is_static: bool) {
    set(headers, "x-content-type-options", "nosniff");
    set(headers, "x-frame-options", "DENY");
    set(headers, "referrer-policy", "same-origin");
    set(
        headers,
        "permissions-policy",
        "camera=(), microphone=(), geolocation=(), payment=(), usb=()",
    );
    set(headers, "cross-origin-opener-policy", "same-origin");
    set(headers, "cross-origin-resource-policy", "same-origin");
    set(headers, "x-robots-tag", "noindex, nofollow");

    match cfg.csp {
        CspMode::Off => {}
        CspMode::ReportOnly => set(headers, "content-security-policy-report-only", &csp_policy(cfg.dev_websocket)),
        CspMode::Enforce => set(headers, "content-security-policy", &csp_policy(cfg.dev_websocket)),
    }
    if cfg.hsts {
        set(headers, "strict-transport-security", "max-age=31536000; includeSubDomains");
    }
    // Trang và dữ liệu riêng tư không được lưu cache (nút Back sau khi đăng xuất không được hiện lại trang cũ)
    if !is_static {
        headers
            .entry(header::CACHE_CONTROL)
            .or_insert(HeaderValue::from_static("no-store"));
    }
}

fn text<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|v| v.to_str().ok())
}

/// Lớp ngoài cùng: chặn yêu cầu ghi từ trang khác, rồi gắn tiêu đề bảo mật vào mọi phản hồi.
pub async fn security_layer(request: Request, next: Next) -> Response {
    let cfg = config();
    let path = request.uri().path().to_string();

    let blocked = {
        let h = request.headers();
        is_cross_site(
            request.method(),
            text(h, "sec-fetch-site"),
            text(h, "origin"),
            text(h, "host"),
            text(h, "x-forwarded-host"),
        )
    };
    if blocked {
        let mut response =
            (StatusCode::FORBIDDEN, "Yêu cầu bị từ chối: nguồn gốc không hợp lệ.").into_response();
        apply_headers(response.headers_mut(), cfg, false);
        return response;
    }

    let mut response = next.run(request).await;
    apply_headers(response.headers_mut(), cfg, is_static_path(&path));
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(hsts: bool, csp: CspMode, dev: bool) -> SecurityConfig {
        SecurityConfig { hsts, csp, dev_websocket: dev }
    }

    #[test]
    fn csp_blocks_foreign_origins_and_framing() {
        let p = csp_policy(false);
        for needle in [
            "default-src 'self'",
            "object-src 'none'",
            "base-uri 'self'",
            "form-action 'self'",
            "frame-ancestors 'none'",
            "connect-src 'self'",
            "'wasm-unsafe-eval'",
        ] {
            assert!(p.contains(needle), "thiếu {needle}");
        }
        assert!(!p.contains('*'), "không được dùng ký tự đại diện");
        // Chỉ cho phép hai origin Google Fonts cần thiết cho giao diện Event Visual.
        assert!(p.contains("https://fonts.googleapis.com"));
        assert!(p.contains("https://fonts.gstatic.com"));
        assert!(!p.contains("http://"));
    }

    #[test]
    fn dev_websocket_only_outside_production() {
        assert!(csp_policy(true).contains("ws://127.0.0.1:3001"));
        assert!(!csp_policy(false).contains("ws://"));
    }

    #[test]
    fn headers_follow_the_config() {
        let mut h = HeaderMap::new();
        apply_headers(&mut h, &cfg(true, CspMode::Enforce, false), false);
        assert_eq!(h["x-content-type-options"], "nosniff");
        assert_eq!(h["x-frame-options"], "DENY");
        assert_eq!(h["cache-control"], "no-store");
        assert!(h.contains_key("content-security-policy"));
        assert!(!h.contains_key("content-security-policy-report-only"));
        assert!(h["strict-transport-security"].to_str().unwrap().starts_with("max-age="));

        let mut report = HeaderMap::new();
        apply_headers(&mut report, &cfg(false, CspMode::ReportOnly, true), false);
        assert!(report.contains_key("content-security-policy-report-only"));
        assert!(!report.contains_key("content-security-policy"));
        assert!(!report.contains_key("strict-transport-security"));

        let mut off = HeaderMap::new();
        apply_headers(&mut off, &cfg(false, CspMode::Off, true), false);
        assert!(!off.contains_key("content-security-policy"));
        assert!(!off.contains_key("content-security-policy-report-only"));
        assert!(off.contains_key("x-frame-options")); // các tiêu đề khác vẫn luôn có
    }

    #[test]
    fn static_files_stay_cacheable() {
        let mut h = HeaderMap::new();
        apply_headers(&mut h, &cfg(false, CspMode::ReportOnly, false), true);
        assert!(!h.contains_key("cache-control"));

        // Cache-Control có sẵn thì không bị ghi đè
        let mut keep = HeaderMap::new();
        keep.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=5"));
        apply_headers(&mut keep, &cfg(false, CspMode::Off, false), false);
        assert_eq!(keep["cache-control"], "private, max-age=5");
    }

    #[test]
    fn static_paths() {
        assert!(is_static_path("/pkg/app.wasm"));
        assert!(is_static_path("/favicon.ico"));
        assert!(is_static_path("/event-visual.css"));
        assert!(!is_static_path("/dashboard"));
        assert!(!is_static_path("/pkgx"));
        assert!(!is_static_path("/export/equipment"));
    }

    #[test]
    fn cross_site_writes_are_blocked() {
        let post = Method::POST;
        // Trình duyệt hiện đại: dựa vào Sec-Fetch-Site
        assert!(is_cross_site(&post, Some("cross-site"), None, Some("app.example"), None));
        assert!(is_cross_site(&post, Some("same-site"), None, Some("app.example"), None));
        assert!(!is_cross_site(&post, Some("same-origin"), None, Some("app.example"), None));
        assert!(!is_cross_site(&post, Some("none"), None, Some("app.example"), None));
        // Không có Sec-Fetch-Site: so Origin với Host
        assert!(!is_cross_site(&post, None, Some("https://app.example"), Some("app.example"), None));
        assert!(is_cross_site(&post, None, Some("https://evil.example"), Some("app.example"), None));
        assert!(is_cross_site(&post, None, Some("null"), Some("app.example"), None));
        assert!(is_cross_site(&post, None, Some("https://app.example:8443"), Some("app.example"), None));
        assert!(!is_cross_site(&post, None, Some("http://127.0.0.1:3000"), Some("127.0.0.1:3000"), None));
        // Sau proxy: Host bị đổi nhưng X-Forwarded-Host giữ tên miền gốc
        assert!(!is_cross_site(&post, None, Some("https://app.example"), Some("internal:8080"), Some("app.example")));
        // Công cụ dòng lệnh không gửi các tiêu đề này
        assert!(!is_cross_site(&post, None, None, Some("app.example"), None));
        // Phương thức chỉ đọc luôn được phép
        assert!(!is_cross_site(&Method::GET, Some("cross-site"), Some("https://evil.example"), None, None));
        assert!(is_cross_site(&Method::DELETE, Some("cross-site"), None, None, None));
    }
}