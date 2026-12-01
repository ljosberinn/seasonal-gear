//! Ports of Laravel's and PHP's string and number helpers.

/// Laravel's `Str::slug`, short of its transliteration, which DB2's English names don't need.
pub fn slug(text: &str) -> String {
    let text = text.replace('_', "-").replace('@', "-at-").to_lowercase();
    let kept: String = text
        .chars()
        .filter(|char| *char == '-' || char.is_alphanumeric() || char.is_whitespace())
        .collect();

    kept.split(|char: char| char == '-' || char.is_whitespace())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// PHP's `number_format($value, $decimals, '.', '')`, which rounds half away from zero on the
/// value's shortest decimal form rather than its binary approximation, so 1.15 gives "1.2".
pub fn number_format(value: f64, decimals: usize) -> String {
    let shortest = value.abs().to_string();
    let (whole, fraction) = shortest.split_once('.').unwrap_or((&shortest, ""));
    let mut digits: Vec<u8> = whole
        .bytes()
        .chain(fraction.bytes().chain(std::iter::repeat(b'0')).take(decimals))
        .collect();

    if fraction.as_bytes().get(decimals).is_some_and(|digit| *digit >= b'5') {
        let mut index = digits.len();

        loop {
            if index == 0 {
                digits.insert(0, b'1');
                break;
            }

            index -= 1;

            if digits[index] == b'9' {
                digits[index] = b'0';
            } else {
                digits[index] += 1;
                break;
            }
        }
    }

    let split = digits.len() - decimals;
    let sign = if value < 0.0 && digits.iter().any(|digit| *digit != b'0') {
        "-"
    } else {
        ""
    };
    let whole = String::from_utf8_lossy(&digits[..split]);

    if decimals == 0 {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{}", String::from_utf8_lossy(&digits[split..]))
    }
}

/// PHP's `round($value, $places)`.
pub fn round(value: f64, places: usize) -> f64 {
    number_format(value, places).parse().unwrap_or(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_format_rounds_the_decimal_value_like_php() {
        assert_eq!(number_format(1.15, 1), "1.2");
        assert_eq!(number_format(0.285, 2), "0.29");
        assert_eq!(number_format(1.005, 2), "1.01");
        assert_eq!(number_format(0.125, 1), "0.1");
        assert_eq!(number_format(9.96, 1), "10.0");
        assert_eq!(number_format(-2.5, 0), "-3");
        assert_eq!(number_format(-0.04, 1), "0.0");
        assert_eq!(number_format(20.0, 1), "20.0");
        assert_eq!(round(31.4999999, 3), 31.5);
    }

    #[test]
    fn slugs_match_laravel() {
        assert_eq!(slug("Marsh and Swamp"), "marsh-and-swamp");
        assert_eq!(slug("Titan-forged"), "titan-forged");
        assert_eq!(
            slug("If applied while behind the target"),
            "if-applied-while-behind-the-target"
        );
        assert_eq!(slug("Ragnaros's  Minions_x"), "ragnaross-minions-x");
    }
}
