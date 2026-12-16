/// 1050 -> "10.50"
pub fn format_cents(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let abs = cents.unsigned_abs();
    format!("{sign}{}.{:02}", abs / 100, abs % 100)
}

/// "10.50" -> 1050. Gives `None` unless it is above 0 with at most 2 decimals.
pub fn parse_cents(text: &str) -> Option<i64> {
    let (whole, decimals) = text.split_once('.').unwrap_or((text, "00"));
    let only_digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !only_digits(whole) || !only_digits(decimals) || decimals.len() > 2 {
        return None;
    }

    let whole: i64 = whole.parse().ok()?;
    let mut cents: i64 = decimals.parse().ok()?;
    if decimals.len() == 1 {
        cents *= 10; // "10.5" means 50 cents
    }

    let total = whole.checked_mul(100)?.checked_add(cents)?;
    (total > 0).then_some(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_good_amounts() {
        for (text, cents) in [
            ("10.50", 1050),
            ("10.5", 1050),
            ("10", 1000),
            ("0.01", 1),
            ("92233720368547758.07", i64::MAX),
        ] {
            assert_eq!(parse_cents(text), Some(cents), "{text}");
        }
    }

    #[test]
    fn rejects_bad_amounts() {
        for text in [
            "",
            "0",
            "0.00",
            "-5",
            "+5",
            "abc",
            "10.150",
            "1.",
            ".5",
            "1.2.3",
            "1e3",
            " 1",
            "92233720368547758.08",
        ] {
            assert_eq!(parse_cents(text), None, "{text}");
        }
    }

    #[test]
    fn formats_cents() {
        assert_eq!(format_cents(1050), "10.50");
        assert_eq!(format_cents(5), "0.05");
        assert_eq!(format_cents(-5), "-0.05");
    }
}
