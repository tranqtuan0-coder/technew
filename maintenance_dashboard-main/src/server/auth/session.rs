use sqlx::types::Uuid;
use sqlx::PgPool;

use super::password::random_bytes;
use super::users::{user_from_row, AuthUser};

/// Số ngày một phiên đăng nhập có hiệu lực.
pub const SESSION_DAYS: i32 = 7;

/// Chuỗi ngẫu nhiên 64 ký tự hex (256 bit) gửi cho trình duyệt.
pub fn new_token() -> String {
    random_bytes::<32>().iter().map(|b| format!("{b:02x}")).collect()
}

/// Tạo phiên mới và trả về chuỗi gốc để đặt vào cookie.
/// Database chỉ lưu mã băm SHA-256 của chuỗi này.
pub async fn create(pool: &PgPool, user_id: Uuid) -> Result<String, sqlx::Error> {
    let token = new_token();
    sqlx::query(
        "INSERT INTO sessions (token_hash, user_id, expires_at) \
         VALUES (encode(sha256(convert_to($1, 'UTF8')), 'hex'), $2, now() + make_interval(days => $3))",
    )
    .bind(&token)
    .bind(user_id)
    .bind(SESSION_DAYS)
    .execute(pool)
    .await?;
    Ok(token)
}

/// Tìm người dùng của một phiên còn hiệu lực. Tài khoản đã bị khóa thì không còn hiệu lực.
pub async fn lookup(pool: &PgPool, token: &str) -> Result<Option<AuthUser>, sqlx::Error> {
    let row: Option<(Uuid, String, String, String, bool)> = sqlx::query_as(
        "SELECT u.id, u.username, u.full_name, u.role, u.must_change_password \
         FROM sessions s JOIN users u ON u.id = s.user_id \
         WHERE s.token_hash = encode(sha256(convert_to($1, 'UTF8')), 'hex') \
           AND s.expires_at > now() AND u.is_active",
    )
    .bind(token)
    .fetch_optional(pool)
    .await?;
    Ok(row.and_then(user_from_row))
}

/// Đăng xuất: xóa phiên.
pub async fn delete(pool: &PgPool, token: &str) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM sessions WHERE token_hash = encode(sha256(convert_to($1, 'UTF8')), 'hex')")
        .bind(token)
        .execute(pool)
        .await?;
    Ok(())
}

/// Dọn các phiên đã hết hạn. Trả về số phiên đã xóa.
pub async fn purge_expired(pool: &PgPool) -> Result<u64, sqlx::Error> {
    Ok(sqlx::query("DELETE FROM sessions WHERE expires_at <= now()")
        .execute(pool)
        .await?
        .rows_affected())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_long_and_unique() {
        let (a, b) = (new_token(), new_token());
        assert_eq!(a.len(), 64);
        assert!(a.bytes().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
    }
}