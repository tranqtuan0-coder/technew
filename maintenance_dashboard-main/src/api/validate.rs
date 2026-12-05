//! Quy tắc kiểm tra dữ liệu. Trình duyệt dùng để báo lỗi sớm,
//! server dùng để kiểm tra thật (không bao giờ tin dữ liệu từ trình duyệt).

pub const MAX_NAME_LEN: usize = 200;
pub const MAX_FULL_NAME_LEN: usize = 100;

pub fn check_code(code: &str) -> Result<(), String> {
    let len = code.chars().count();
    let chars_ok = code
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if (2..=32).contains(&len) && chars_ok {
        Ok(())
    } else {
        Err("Mã thiết bị dài 2 đến 32 ký tự, chỉ gồm chữ cái không dấu, số, dấu chấm, gạch dưới, gạch ngang."
            .to_string())
    }
}

pub fn check_name(name: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Tên thiết bị không được để trống.".to_string());
    }
    if name.chars().count() > MAX_NAME_LEN {
        return Err(format!("Tên thiết bị tối đa {MAX_NAME_LEN} ký tự."));
    }
    Ok(())
}

pub fn check_optional(label: &str, value: Option<&str>, max: usize) -> Result<(), String> {
    match value {
        Some(v) if v.chars().count() > max => Err(format!("{label} tối đa {max} ký tự.")),
        _ => Ok(()),
    }
}

/// Tên đăng nhập: chữ thường không dấu, số, dấu chấm, gạch dưới, gạch ngang; 3 đến 32 ký tự.
/// Khớp đúng ràng buộc `users_username_format` của database.
pub fn check_username(username: &str) -> Result<(), String> {
    let len = username.chars().count();
    let chars_ok = username
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-'));
    if (3..=32).contains(&len) && chars_ok {
        Ok(())
    } else {
        Err("Tên đăng nhập dài 3 đến 32 ký tự, chỉ gồm chữ thường không dấu, số, dấu chấm, gạch dưới, gạch ngang."
            .to_string())
    }
}

pub fn check_full_name(name: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Họ tên không được để trống.".to_string());
    }
    if name.chars().count() > MAX_FULL_NAME_LEN {
        return Err(format!("Họ tên tối đa {MAX_FULL_NAME_LEN} ký tự."));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes() {
        assert!(check_code("A0001").is_ok());
        assert!(check_code("PCCC01").is_ok());
        assert!(check_code("tb-01.a_2").is_ok());
        assert!(check_code("A").is_err()); // quá ngắn
        assert!(check_code("A 01").is_err()); // có khoảng trắng
        assert!(check_code("Đ0001").is_err()); // có dấu
        assert!(check_code("A/01").is_err()); // ký tự phá đường dẫn
        assert!(check_code(&"A".repeat(33)).is_err());
    }

    #[test]
    fn names_and_optional_fields() {
        assert!(check_name("Bơm nước 01").is_ok());
        assert!(check_name("   ").is_err());
        assert!(check_name(&"x".repeat(201)).is_err());
        assert!(check_optional("Vị trí", None, 10).is_ok());
        assert!(check_optional("Vị trí", Some("abc"), 10).is_ok());
        assert!(check_optional("Vị trí", Some("abcdefghijk"), 10).is_err());
    }

    #[test]
    fn usernames() {
        assert!(check_username("nguyenvana").is_ok());
        assert!(check_username("an.tran-02").is_ok());
        assert!(check_username("Admin").is_err()); // viết hoa
        assert!(check_username("ab").is_err()); // quá ngắn
        assert!(check_username("nguyễnvăn").is_err()); // có dấu
        assert!(check_username("a b c").is_err()); // có khoảng trắng
        assert!(check_username(&"a".repeat(33)).is_err());
    }

    #[test]
    fn full_names() {
        assert!(check_full_name("Nguyễn Văn An").is_ok());
        assert!(check_full_name("  ").is_err());
        assert!(check_full_name(&"x".repeat(101)).is_err());
    }
}