use std::sync::OnceLock;

use argon2::password_hash::rand_core::{OsRng, RngCore};
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;

pub const MIN_PASSWORD_LEN: usize = 10;
pub const MAX_PASSWORD_LEN: usize = 128;

/// Các mẫu quá dễ đoán: mật khẩu chứa một trong các chuỗi này (không phân biệt hoa thường) bị từ chối.
const WEAK_PATTERNS: &[&str] = &[
    "password", "passw0rd", "matkhau", "qwerty", "12345678", "87654321", "abcdefgh", "iloveyou",
    "letmein", "welcome", "admin123", "changeme", "baotri123", "1q2w3e4r", "qazwsx",
];

/// Băm mật khẩu bằng Argon2id. Kết quả là một chuỗi chứa cả "muối" ngẫu nhiên và tham số,
/// nên mỗi lần băm cùng một mật khẩu cho ra chuỗi khác nhau.
pub fn hash_password(password: &str) -> Result<String, String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| format!("Không mã hóa được mật khẩu: {e}"))
}

pub fn verify_password(password: &str, stored_hash: &str) -> bool {
    match PasswordHash::new(stored_hash) {
        Ok(parsed) => Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok(),
        Err(_) => false,
    }
}

/// Chạy một phép kiểm tra giả để thời gian phản hồi khi tên đăng nhập không tồn tại
/// không khác thời gian khi tên có thật.
pub fn dummy_verify(password: &str) {
    static DUMMY: OnceLock<String> = OnceLock::new();
    let hash = DUMMY.get_or_init(|| hash_password("mat-khau-gia-khong-ai-dung").unwrap_or_default());
    let _ = verify_password(password, hash);
}

/// Quy tắc cho mật khẩu do người dùng tự đặt.
pub fn validate_new_password(password: &str, username: &str) -> Result<(), String> {
    let len = password.chars().count();
    if len < MIN_PASSWORD_LEN {
        return Err(format!("Mật khẩu phải có ít nhất {MIN_PASSWORD_LEN} ký tự"));
    }
    if len > MAX_PASSWORD_LEN {
        return Err(format!("Mật khẩu không được dài quá {MAX_PASSWORD_LEN} ký tự"));
    }

    let lower = password.to_lowercase();
    let username = username.trim().to_lowercase();
    if !username.is_empty() && lower.contains(&username) {
        return Err("Mật khẩu không được chứa tên đăng nhập".to_string());
    }
    if password.chars().all(|c| c.is_ascii_digit()) {
        return Err("Mật khẩu không được chỉ gồm chữ số".to_string());
    }
    if let Some(first) = password.chars().next() {
        if password.chars().all(|c| c == first) {
            return Err("Mật khẩu không được gồm toàn ký tự giống nhau".to_string());
        }
    }
    if WEAK_PATTERNS.iter().any(|p| lower.contains(p)) {
        return Err(
            "Mật khẩu chứa mẫu quá dễ đoán (ví dụ password, matkhau, qwerty, 12345678). Hãy chọn mật khẩu khác"
                .to_string(),
        );
    }
    Ok(())
}

/// N byte ngẫu nhiên từ bộ sinh số ngẫu nhiên an toàn của hệ điều hành.
pub fn random_bytes<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    OsRng.fill_bytes(&mut bytes);
    bytes
}

/// Bảng chữ cái đã bỏ các ký tự dễ nhầm (i, l, o, I, O, 0, 1).
const ALPHABET: &[u8] = b"abcdefghjkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// Mật khẩu tạm 12 ký tự, dễ đọc, dễ chép.
pub fn generate_temp_password() -> String {
    random_bytes::<12>()
        .iter()
        .map(|b| ALPHABET[(*b as usize) % ALPHABET.len()] as char)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_and_verify_round_trip() {
        let hash = hash_password("Mat-khau-thu-123").unwrap();
        assert!(hash.starts_with("$argon2id$"));
        assert!(verify_password("Mat-khau-thu-123", &hash));
        assert!(!verify_password("mat-khau-sai", &hash));
        // Cùng mật khẩu nhưng muối khác nhau thì chuỗi băm khác nhau
        assert_ne!(hash, hash_password("Mat-khau-thu-123").unwrap());
    }

    #[test]
    fn broken_hash_never_verifies() {
        assert!(!verify_password("abc", "khong-phai-chuoi-bam"));
    }

    #[test]
    fn new_password_rules() {
        assert!(validate_new_password("ngan", "an").is_err());
        assert!(validate_new_password("chin-ky-tu", "an").is_ok()); // đúng 10 ký tự
        assert!(validate_new_password("chin-ky-t", "an").is_err()); // 9 ký tự
        assert!(validate_new_password("nguyenvana2026", "nguyenvana").is_err());
        assert!(validate_new_password("Mot-mat-khau-tot-77", "nguyenvana").is_ok());
        assert!(validate_new_password(&"a-1".repeat(50), "x").is_err()); // dài quá 128
    }

    #[test]
    fn weak_patterns_are_rejected() {
        // Tên đăng nhập "nguoidung" không xuất hiện trong các mật khẩu bên dưới,
        // nên mỗi dòng chỉ thử đúng một quy tắc.
        let user = "nguoidung";
        let reason = |password: &str| validate_new_password(password, user).unwrap_err();

        assert!(reason("1234567890").contains("chữ số")); // chỉ gồm chữ số
        assert!(reason("aaaaaaaaaaaa").contains("giống nhau")); // toàn ký tự giống nhau
        assert!(reason("MyPassword2026").contains("dễ đoán")); // chứa "password"
        assert!(reason("Qwerty-abc-99").contains("dễ đoán")); // chứa "qwerty"
        assert!(reason("matkhau12345").contains("dễ đoán")); // chứa "matkhau"
        assert!(reason("Cam-on-nguoidung-77").contains("tên đăng nhập")); // chứa tên đăng nhập

        // Mật khẩu tốt thì được chấp nhận
        assert!(validate_new_password("Cam-on-ban-77x", user).is_ok());
    }

    #[test]
    fn temp_password_shape() {
        let p = generate_temp_password();
        assert_eq!(p.chars().count(), 12);
        assert!(p.bytes().all(|b| ALPHABET.contains(&b)));
        assert_ne!(p, generate_temp_password());
    }

    #[test]
    fn generated_temp_passwords_pass_the_policy() {
        for _ in 0..20 {
            assert!(validate_new_password(&generate_temp_password(), "nguoidung").is_ok());
        }
    }
}