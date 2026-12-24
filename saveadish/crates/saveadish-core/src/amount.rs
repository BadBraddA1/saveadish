//! Kitchen amount parsing, scaling, and readable fraction formatting.

const UNICODE_FRACTIONS: &[(char, u32, u32)] = &[
    ('½', 1, 2),
    ('⅓', 1, 3),
    ('⅔', 2, 3),
    ('¼', 1, 4),
    ('¾', 3, 4),
    ('⅕', 1, 5),
    ('⅖', 2, 5),
    ('⅗', 3, 5),
    ('⅘', 4, 5),
    ('⅙', 1, 6),
    ('⅚', 5, 6),
    ('⅛', 1, 8),
    ('⅜', 3, 8),
    ('⅝', 5, 8),
    ('⅞', 7, 8),
];

const KITCHEN_FRACTIONS: &[(f64, &str)] = &[
    (1.0 / 8.0, "1/8"),
    (1.0 / 4.0, "1/4"),
    (1.0 / 3.0, "1/3"),
    (3.0 / 8.0, "3/8"),
    (1.0 / 2.0, "1/2"),
    (5.0 / 8.0, "5/8"),
    (2.0 / 3.0, "2/3"),
    (3.0 / 4.0, "3/4"),
    (7.0 / 8.0, "7/8"),
];

pub(crate) fn unicode_fraction(ch: char) -> Option<(u32, u32)> {
    UNICODE_FRACTIONS
        .iter()
        .find(|(symbol, _, _)| *symbol == ch)
        .map(|(_, num, den)| (*num, *den))
}

/// Parse a leading kitchen amount and return `(display, value, rest)`.
pub(crate) fn parse_amount_prefix(input: &str) -> Option<(String, f64, &str)> {
    let input = input.trim_start();
    if input.is_empty() {
        return None;
    }

    if let Some(parsed) = parse_mixed_number(input) {
        return Some(parsed);
    }
    if let Some(parsed) = parse_ascii_fraction_prefix(input) {
        return Some(parsed);
    }
    if let Some(parsed) = parse_unicode_amount(input) {
        return Some(parsed);
    }
    parse_decimal_or_integer(input)
}

pub(crate) fn parse_amount_value(amount: &str) -> Option<f64> {
    let trimmed = amount.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (display, value, rest) = parse_amount_prefix(trimmed)?;
    if rest.trim().is_empty() && !display.is_empty() {
        Some(value)
    } else {
        None
    }
}

/// Scale a kitchen amount and return a readable result.
pub fn scale_amount(amount: &str, factor: f64) -> String {
    if !factor.is_finite() {
        return amount.to_string();
    }
    match parse_amount_value(amount) {
        Some(value) => format_kitchen_amount(value * factor),
        None => amount.to_string(),
    }
}

pub(crate) fn format_kitchen_amount(value: f64) -> String {
    if !value.is_finite() {
        return String::new();
    }

    let negative = value < 0.0;
    let value = value.abs();
    let nearest_int = value.round();
    if (value - nearest_int).abs() < 1e-6 {
        return signed(negative, format!("{}", nearest_int as i64));
    }

    let whole = value.floor();
    let frac = value - whole;
    if (1.0 - frac).abs() < 1e-6 {
        return signed(negative, format!("{}", whole as i64 + 1));
    }

    if let Some(label) = nearest_kitchen_fraction(frac) {
        if whole < 1.0 {
            return signed(negative, label.to_string());
        }
        return signed(negative, format!("{} {label}", whole as i64));
    }

    let rounded = (value * 100.0).round() / 100.0;
    if (rounded - rounded.round()).abs() < 1e-9 {
        return signed(negative, format!("{}", rounded.round() as i64));
    }
    let mut text = format!("{rounded:.2}");
    while text.contains('.') && text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    signed(negative, text)
}

fn signed(negative: bool, text: String) -> String {
    if negative && text != "0" {
        format!("-{text}")
    } else {
        text
    }
}

fn nearest_kitchen_fraction(frac: f64) -> Option<&'static str> {
    KITCHEN_FRACTIONS
        .iter()
        .find(|(value, _)| (frac - *value).abs() <= 0.02)
        .map(|(_, label)| *label)
}

fn parse_mixed_number(input: &str) -> Option<(String, f64, &str)> {
    let (whole, after_whole) = take_integer(input)?;
    let after_sep = skip_mixed_separator(after_whole)?;
    if let Some((num, den, rest)) = take_ascii_fraction(after_sep) {
        let value = whole as f64 + (num as f64 / den as f64);
        return Some((format!("{whole} {num}/{den}"), value, rest));
    }
    let mut chars = after_sep.chars();
    let ch = chars.next()?;
    let (num, den) = unicode_fraction(ch)?;
    let rest = chars.as_str();
    let value = whole as f64 + (num as f64 / den as f64);
    Some((format!("{whole} {num}/{den}"), value, rest))
}

fn parse_ascii_fraction_prefix(input: &str) -> Option<(String, f64, &str)> {
    let (num, den, rest) = take_ascii_fraction(input)?;
    Some((format!("{num}/{den}"), num as f64 / den as f64, rest))
}

fn parse_unicode_amount(input: &str) -> Option<(String, f64, &str)> {
    let mut chars = input.chars();
    if let Some((whole, after_whole)) = take_integer(input) {
        let mut rest_chars = after_whole.chars();
        if let Some(ch) = rest_chars.next() {
            if let Some((num, den)) = unicode_fraction(ch) {
                let value = whole as f64 + (num as f64 / den as f64);
                return Some((format!("{whole} {num}/{den}"), value, rest_chars.as_str()));
            }
        }
    }

    let ch = chars.next()?;
    let (num, den) = unicode_fraction(ch)?;
    Some((
        format!("{num}/{den}"),
        num as f64 / den as f64,
        chars.as_str(),
    ))
}

fn parse_decimal_or_integer(input: &str) -> Option<(String, f64, &str)> {
    let (whole, after_whole) = take_digit_run(input)?;
    if let Some(after_dot) = after_whole.strip_prefix('.') {
        if let Some((frac_digits, rest)) = take_digit_run(after_dot) {
            let display = format!("{whole}.{frac_digits}");
            let value = display.parse::<f64>().ok()?;
            return Some((display, value, rest));
        }
    }
    let value = whole.parse::<f64>().ok()?;
    Some((whole.to_string(), value, after_whole))
}

fn take_integer(input: &str) -> Option<(u64, &str)> {
    let (digits, rest) = take_digit_run(input)?;
    let value = digits.parse::<u64>().ok()?;
    Some((value, rest))
}

fn take_digit_run(input: &str) -> Option<(&str, &str)> {
    let end = input
        .char_indices()
        .find(|(_, ch)| !ch.is_ascii_digit())
        .map(|(idx, _)| idx)
        .unwrap_or(input.len());
    if end == 0 {
        None
    } else {
        Some((&input[..end], &input[end..]))
    }
}

fn take_ascii_fraction(input: &str) -> Option<(u32, u32, &str)> {
    let (num_digits, after_num) = take_digit_run(input)?;
    let after_slash = after_num.strip_prefix('/')?;
    let (den_digits, rest) = take_digit_run(after_slash)?;
    let num = num_digits.parse::<u32>().ok()?;
    let den = den_digits.parse::<u32>().ok()?;
    if den == 0 {
        return None;
    }
    Some((num, den, rest))
}

fn skip_mixed_separator(input: &str) -> Option<&str> {
    let mut chars = input.chars();
    let first = chars.next()?;
    if first == '-' || first == '–' {
        let rest = chars.as_str().trim_start();
        return Some(rest);
    }
    if first.is_whitespace() {
        return Some(input.trim_start());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_half_times_two_to_one() {
        assert_eq!(scale_amount("1/2", 2.0), "1");
    }

    #[test]
    fn scales_one_times_one_and_a_half() {
        assert_eq!(scale_amount("1", 1.5), "1 1/2");
    }

    #[test]
    fn scales_mixed_number_and_unicode_fraction() {
        assert_eq!(scale_amount("1 1/2", 2.0), "3");
        assert_eq!(scale_amount("½", 2.0), "1");
        assert_eq!(scale_amount("1/3", 2.0), "2/3");
    }

    #[test]
    fn leaves_unparseable_amounts_unchanged() {
        assert_eq!(scale_amount("to taste", 2.0), "to taste");
        assert_eq!(scale_amount("", 2.0), "");
    }

    #[test]
    fn parses_common_amount_prefixes() {
        let (display, value, rest) = parse_amount_prefix("1 1/2 cups flour").unwrap();
        assert_eq!(display, "1 1/2");
        assert!((value - 1.5).abs() < 1e-9);
        assert_eq!(rest.trim_start(), "cups flour");

        let (display, value, rest) = parse_amount_prefix("½ tsp salt").unwrap();
        assert_eq!(display, "1/2");
        assert!((value - 0.5).abs() < 1e-9);
        assert_eq!(rest.trim_start(), "tsp salt");
    }
}
