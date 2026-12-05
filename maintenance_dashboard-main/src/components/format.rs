/// Số nguyên kiểu Việt Nam: dấu chấm ngăn cách hàng nghìn (1324 -> "1.324").
pub fn fmt_int(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

/// Phần trăm một chữ số thập phân, dấu phẩy kiểu Việt Nam (39,7%).
pub fn fmt_percent(count: i64, total: i64) -> String {
    if total <= 0 {
        return "0%".to_string();
    }
    format!("{:.1}%", count as f64 * 100.0 / total as f64).replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thousands_separator() {
        assert_eq!(fmt_int(0), "0");
        assert_eq!(fmt_int(494), "494");
        assert_eq!(fmt_int(1324), "1.324");
        assert_eq!(fmt_int(1_000_000), "1.000.000");
        assert_eq!(fmt_int(-1500), "-1.500");
    }

    #[test]
    fn percent_uses_comma() {
        assert_eq!(fmt_percent(196, 494), "39,7%");
        assert_eq!(fmt_percent(2, 494), "0,4%");
        assert_eq!(fmt_percent(1, 0), "0%");
    }
}