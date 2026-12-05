use std::collections::HashMap;
use std::net::IpAddr;

use axum::http::HeaderMap;
use sqlx::PgPool;

/// Số lần nhập sai của MỘT tên đăng nhập (tính từ lần đăng nhập thành công gần nhất) trước khi bị khóa tạm.
pub const MAX_FAILURES_PER_USER: i64 = 5;
/// Số lần nhập sai từ MỘT địa chỉ IP (mọi tên đăng nhập) trước khi bị chặn tạm.
pub const MAX_FAILURES_PER_IP: i64 = 30;
/// Cửa sổ thời gian tính lần sai, và cũng là thời gian khóa (tính từ lần sai gần nhất).
pub const WINDOW_MINUTES: i64 = 15;
/// Giới hạn độ dài đầu vào: chuỗi dài hơn chắc chắn là sai, không tốn công băm.
pub const MAX_USERNAME_BYTES: usize = 128;
pub const MAX_PASSWORD_BYTES: usize = 512;

const STORED_USERNAME_CHARS: usize = 64;
const RETENTION_DAYS: i32 = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Allowed,
    Locked { minutes: i64 },
}

/// Chuẩn hóa tên đăng nhập người dùng gõ: bỏ khoảng trắng đầu/cuối, chữ thường, bỏ ký tự điều khiển, tối đa 64 ký tự.
pub fn normalize_username(raw: &str) -> String {
    raw.trim()
        .to_lowercase()
        .chars()
        .filter(|c| !c.is_control())
        .take(STORED_USERNAME_CHARS)
        .collect()
}

/// Số phút còn lại (làm tròn lên, tối thiểu 1).
pub fn minutes_left(seconds: f64) -> i64 {
    if !seconds.is_finite() || seconds <= 0.0 {
        return 1;
    }
    ((seconds / 60.0).ceil() as i64).max(1)
}

pub fn locked_message(minutes: i64) -> String {
    format!("Đăng nhập sai quá nhiều lần. Vui lòng thử lại sau {minutes} phút.")
}

/// Quyết định cho phép hay khóa. `ip_known = false` (không xác định được IP) thì bỏ qua giới hạn theo IP,
/// để khỏi khóa nhầm mọi người dùng chung một nhóm "không rõ".
pub fn decide(user_failures: i64, user_secs: f64, ip_failures: i64, ip_secs: f64, ip_known: bool) -> Decision {
    let mut minutes = 0;
    if user_failures >= MAX_FAILURES_PER_USER {
        minutes = minutes.max(minutes_left(user_secs));
    }
    if ip_known && ip_failures >= MAX_FAILURES_PER_IP {
        minutes = minutes.max(minutes_left(ip_secs));
    }
    if minutes > 0 {
        Decision::Locked { minutes }
    } else {
        Decision::Allowed
    }
}

/// Chọn địa chỉ IP của người dùng.
/// - `trust_proxy = false`: địa chỉ của kết nối trực tiếp (chạy trên máy bạn, không qua proxy).
/// - `trust_proxy = true`: chỉ tin MỘT tiêu đề do proxy tin cậy đặt (biến CLIENT_IP_HEADER, ví dụ `cf-connecting-ip` trên Render).
///   Tiêu đề thiếu hoặc không phải một địa chỉ IP thì trả "unknown" (tắt giới hạn theo IP, giữ giới hạn theo tên đăng nhập).
///   KHÔNG dùng X-Forwarded-For: nhiều proxy (gồm Render) NỐI THÊM vào giá trị người gửi tự khai,
///   nên phần tử đầu giả mạo được còn phần tử cuối là IP của proxy.
pub fn pick_ip(trust_proxy: bool, header_value: Option<&str>, peer: Option<IpAddr>) -> String {
    if trust_proxy {
        return header_value
            .and_then(|v| v.trim().parse::<IpAddr>().ok())
            .map(|ip| ip.to_string())
            .unwrap_or_else(|| "unknown".to_string());
    }
    peer.map(|ip| ip.to_string()).unwrap_or_else(|| "unknown".to_string())
}

/// Địa chỉ IP của yêu cầu hiện tại.
/// Khi chạy sau proxy ở môi trường thật: TRUST_PROXY=true và CLIENT_IP_HEADER=<tên tiêu đề>.
pub fn client_ip(headers: &HeaderMap, peer: Option<IpAddr>) -> String {
    let trust = std::env::var("TRUST_PROXY")
        .map(|v| v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    let header_name = std::env::var("CLIENT_IP_HEADER")
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let value = if header_name.is_empty() {
        None
    } else {
        headers.get(header_name.as_str()).and_then(|v| v.to_str().ok())
    };
    pick_ip(trust, value, peer)
}

/// $1 = tên đăng nhập, $2 = IP, $3 = số phút của cửa sổ.
/// Trả về: (số lần sai của tên kể từ lần thành công gần nhất, số giây còn khóa,
///          số lần sai của IP trong cửa sổ, số giây còn chặn).
const CHECK_SQL: &str = "
SELECT
  (SELECT count(*) FROM login_attempts a
    WHERE a.username = $1 AND NOT a.success
      AND a.created_at > now() - make_interval(mins => $3)
      AND a.created_at > coalesce(
            (SELECT max(s.created_at) FROM login_attempts s WHERE s.username = $1 AND s.success),
            '-infinity'::timestamptz))::bigint,
  coalesce((SELECT extract(epoch from (max(a.created_at) + make_interval(mins => $3) - now()))
              FROM login_attempts a
             WHERE a.username = $1 AND NOT a.success
               AND a.created_at > now() - make_interval(mins => $3)), 0)::float8,
  (SELECT count(*) FROM login_attempts a
    WHERE a.ip = $2 AND NOT a.success
      AND a.created_at > now() - make_interval(mins => $3))::bigint,
  coalesce((SELECT extract(epoch from (max(a.created_at) + make_interval(mins => $3) - now()))
              FROM login_attempts a
             WHERE a.ip = $2 AND NOT a.success
               AND a.created_at > now() - make_interval(mins => $3)), 0)::float8
";

/// Các tên đang bị khóa đăng nhập (đủ số lần sai trong cửa sổ, chưa có lần thành công nào sau đó).
/// $1 = số phút, $2 = ngưỡng. Trả về tên và số giây còn khóa.
const LOCKED_SQL: &str = "
SELECT a.username,
       extract(epoch from (max(a.created_at) + make_interval(mins => $1) - now()))::float8
FROM login_attempts a
WHERE NOT a.success
  AND a.created_at > now() - make_interval(mins => $1)
  AND a.created_at > coalesce(
        (SELECT max(s.created_at) FROM login_attempts s WHERE s.username = a.username AND s.success),
        '-infinity'::timestamptz)
GROUP BY a.username
HAVING count(*) >= $2
";

/// Kiểm tra trước khi thử mật khẩu: có đang bị khóa tạm không.
pub async fn check(pool: &PgPool, username: &str, ip: &str) -> Result<Decision, sqlx::Error> {
    let (user_failures, user_secs, ip_failures, ip_secs): (i64, f64, i64, f64) = sqlx::query_as(CHECK_SQL)
        .bind(username)
        .bind(ip)
        .bind(WINDOW_MINUTES as i32)
        .fetch_one(pool)
        .await?;
    Ok(decide(user_failures, user_secs, ip_failures, ip_secs, ip != "unknown"))
}

/// Ghi một lần thử đã được đánh giá (không ghi các lần bị từ chối vì đang khóa).
pub async fn record(pool: &PgPool, username: &str, ip: &str, success: bool) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO login_attempts (username, ip, success) VALUES ($1, $2, $3)")
        .bind(username)
        .bind(ip)
        .bind(success)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn locked_usernames(pool: &PgPool) -> Result<HashMap<String, f64>, sqlx::Error> {
    let rows: Vec<(String, f64)> = sqlx::query_as(LOCKED_SQL)
        .bind(WINDOW_MINUTES as i32)
        .bind(MAX_FAILURES_PER_USER)
        .fetch_all(pool)
        .await?;
    Ok(rows.into_iter().collect())
}

/// Xóa các lần sai gần đây của một tên (mở khóa). Trả về số bản ghi đã xóa.
pub async fn clear_failures(pool: &PgPool, username: &str) -> Result<u64, sqlx::Error> {
    Ok(sqlx::query(
        "DELETE FROM login_attempts \
         WHERE username = $1 AND NOT success AND created_at > now() - make_interval(mins => $2)",
    )
    .bind(normalize_username(username))
    .bind(WINDOW_MINUTES as i32)
    .execute(pool)
    .await?
    .rows_affected())
}

/// Dọn các bản ghi quá cũ (giữ 60 ngày).
pub async fn purge_old(pool: &PgPool) -> Result<u64, sqlx::Error> {
    Ok(
        sqlx::query("DELETE FROM login_attempts WHERE created_at < now() - make_interval(days => $1)")
            .bind(RETENTION_DAYS)
            .execute(pool)
            .await?
            .rows_affected(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usernames_are_normalized() {
        assert_eq!(normalize_username("  Admin  "), "admin");
        assert_eq!(normalize_username("NGUYỄN"), "nguyễn");
        assert_eq!(normalize_username("a\u{7}b\nc"), "abc"); // bỏ ký tự điều khiển
        assert_eq!(normalize_username(&"x".repeat(100)).chars().count(), 64);
        assert_eq!(normalize_username("   "), "");
    }

    #[test]
    fn minutes_are_rounded_up() {
        assert_eq!(minutes_left(1.0), 1);
        assert_eq!(minutes_left(60.0), 1);
        assert_eq!(minutes_left(61.0), 2);
        assert_eq!(minutes_left(899.5), 15);
        assert_eq!(minutes_left(0.0), 1);
        assert_eq!(minutes_left(-5.0), 1);
        assert_eq!(minutes_left(f64::NAN), 1);
        assert!(locked_message(3).contains("3 phút"));
    }

    #[test]
    fn decisions_follow_the_limits() {
        // Dưới ngưỡng thì cho phép
        assert_eq!(decide(4, 600.0, 29, 600.0, true), Decision::Allowed);
        // Đủ số lần sai của một tên: khóa, số phút theo thời gian còn lại
        assert_eq!(decide(5, 600.0, 0, 0.0, true), Decision::Locked { minutes: 10 });
        // Đủ số lần sai từ một IP
        assert_eq!(decide(0, 0.0, 30, 300.0, true), Decision::Locked { minutes: 5 });
        // Không xác định được IP thì bỏ qua giới hạn theo IP
        assert_eq!(decide(0, 0.0, 99, 300.0, false), Decision::Allowed);
        // Cả hai cùng vượt: lấy thời gian dài hơn
        assert_eq!(decide(5, 120.0, 30, 840.0, true), Decision::Locked { minutes: 14 });
    }

    #[test]
    fn client_ip_comes_from_the_trusted_header_only() {
        let peer: Option<IpAddr> = Some("10.0.0.1".parse().unwrap());
        // Sau proxy tin cậy: chỉ dùng tiêu đề đã cấu hình
        assert_eq!(pick_ip(true, Some("203.0.113.7"), peer), "203.0.113.7");
        assert_eq!(pick_ip(true, Some(" 2001:db8::1 "), peer), "2001:db8::1");
        // Thiếu hoặc hỏng: "unknown", TUYỆT ĐỐI không quay về IP của proxy (peer)
        assert_eq!(pick_ip(true, None, peer), "unknown");
        assert_eq!(pick_ip(true, Some("không-phải-ip"), peer), "unknown");
        assert_eq!(pick_ip(true, Some("1.2.3.4, 5.6.7.8"), peer), "unknown");
        // Không tin proxy: bỏ qua mọi tiêu đề, dùng kết nối trực tiếp
        assert_eq!(pick_ip(false, Some("203.0.113.7"), peer), "10.0.0.1");
        assert_eq!(pick_ip(false, None, Some("::1".parse().unwrap())), "::1");
        assert_eq!(pick_ip(false, None, None), "unknown");
    }
}