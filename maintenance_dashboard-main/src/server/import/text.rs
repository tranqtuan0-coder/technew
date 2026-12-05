use unicode_normalization::UnicodeNormalization;

/// Chuẩn hóa văn bản từ CSV: Unicode NFC, bỏ khoảng trắng đầu/cuối, gộp khoảng trắng liên tiếp.
/// `split_whitespace` cũng xử lý được khoảng trắng không ngắt dòng mà Excel hay chèn vào.
pub fn clean(s: &str) -> String {
    let normalized: String = s.nfc().collect();
    normalized.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Như `clean`, nhưng chuỗi rỗng thành `None` (sẽ lưu NULL trong database).
pub fn clean_opt(s: &str) -> Option<String> {
    let cleaned = clean(s);
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned)
    }
}

/// Khóa để so sánh: đã chuẩn hóa và không phân biệt hoa thường.
pub fn key(s: &str) -> String {
    clean(s).to_uppercase()
}

/// "6 tháng" -> 6, "1 năm" -> 12. Không hiểu hoặc ngoài khoảng 1..=12 thì trả `None`.
pub fn parse_frequency(label: &str) -> Option<i32> {
    let lower = clean(label).to_lowercase();
    let mut parts = lower.split(' ');
    let n: i32 = parts.next()?.parse().ok()?;
    let months = match parts.next()? {
        "tháng" => n,
        "năm" => n.checked_mul(12)?,
        _ => return None,
    };
    (1..=12).contains(&months).then_some(months)
}

/// Số tháng bảo trì mong đợi trong một năm, nếu chu kỳ chia hết 12 tháng.
pub fn expected_marks(months: i32) -> Option<usize> {
    if months > 0 && 12 % months == 0 {
        Some((12 / months) as usize)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frequency_is_parsed() {
        assert_eq!(parse_frequency("6 tháng"), Some(6));
        assert_eq!(parse_frequency(" 3  Tháng "), Some(3));
        assert_eq!(parse_frequency("1 năm"), Some(12));
        assert_eq!(parse_frequency("13 tháng"), None);
        assert_eq!(parse_frequency("hàng quý"), None);
    }

    #[test]
    fn expected_marks_per_year() {
        assert_eq!(expected_marks(6), Some(2));
        assert_eq!(expected_marks(3), Some(4));
        assert_eq!(expected_marks(1), Some(12));
        assert_eq!(expected_marks(12), Some(1));
        assert_eq!(expected_marks(5), None);
    }

    #[test]
    fn text_is_cleaned() {
        assert_eq!(clean("  Dàn   lạnh \u{a0}01 "), "Dàn lạnh 01");
        assert_eq!(key("Điện lạnh"), key("ĐIỆN LẠNH"));
        assert_eq!(clean_opt("   "), None);
    }
}