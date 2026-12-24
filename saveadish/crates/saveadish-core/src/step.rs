//! Step text parsing and cook-timer duration extraction.

use crate::Step;

const TIME_UNITS: &[(&str, f64)] = &[
    ("minutes", 1.0),
    ("minute", 1.0),
    ("mins", 1.0),
    ("min", 1.0),
    ("hours", 60.0),
    ("hour", 60.0),
    ("hrs", 60.0),
    ("hr", 60.0),
    ("seconds", 1.0 / 60.0),
    ("second", 1.0 / 60.0),
    ("secs", 1.0 / 60.0),
    ("sec", 1.0 / 60.0),
    ("h", 60.0),
];

pub fn parse_step_line(line: &str) -> Step {
    let text = line.trim().to_string();
    let timer_minutes = first_duration_minutes(&text);
    Step {
        text,
        timer_minutes,
    }
}

fn first_duration_minutes(text: &str) -> Option<f64> {
    let mut index = 0;

    while index < text.len() {
        if !text.is_char_boundary(index) {
            index += 1;
            continue;
        }
        let rest = &text[index..];
        if rest.chars().next().is_some_and(|ch| ch.is_ascii_digit()) {
            if let Some(minutes) = parse_duration_at(rest) {
                return Some(minutes);
            }
            index += rest.chars().next().map(char::len_utf8).unwrap_or(1);
            continue;
        }
        index += rest.chars().next().map(char::len_utf8).unwrap_or(1);
    }
    None
}

fn parse_duration_at(input: &str) -> Option<f64> {
    let (first, after_first) = take_number(input)?;
    let mut consumed = input.len() - after_first.len();
    let mut longer = first;

    let after_space = skip_ws(after_first);
    if let Some(after_range) = take_range_separator(after_space) {
        let after_range_space = skip_ws(after_range);
        if let Some((second, after_second)) = take_number(after_range_space) {
            longer = first.max(second);
            consumed = input.len() - after_second.len();
        }
    }

    let after_amount = &input[consumed..];
    let after_unit_space = skip_ws(after_amount);
    let (scale, _) = take_time_unit(after_unit_space)?;
    Some(longer * scale)
}

fn take_number(input: &str) -> Option<(f64, &str)> {
    let mut end = 0;
    let mut seen_digit = false;
    let mut seen_dot = false;
    for (idx, ch) in input.char_indices() {
        if ch.is_ascii_digit() {
            seen_digit = true;
            end = idx + ch.len_utf8();
            continue;
        }
        if ch == '.' && !seen_dot && seen_digit {
            let next = input[idx + 1..].chars().next();
            if next.is_some_and(|n| n.is_ascii_digit()) {
                seen_dot = true;
                end = idx + ch.len_utf8();
                continue;
            }
        }
        break;
    }
    if !seen_digit {
        return None;
    }
    let value = input[..end].parse::<f64>().ok()?;
    Some((value, &input[end..]))
}

fn skip_ws(input: &str) -> &str {
    input.trim_start()
}

fn take_range_separator(input: &str) -> Option<&str> {
    if let Some(rest) = input.strip_prefix('-') {
        return Some(rest);
    }
    if let Some(rest) = input.strip_prefix('–') {
        return Some(rest);
    }
    if let Some(rest) = input.strip_prefix('—') {
        return Some(rest);
    }
    let lower = input.to_lowercase();
    if lower.starts_with("to") {
        let after = &input[2..];
        if after.is_empty() || after.chars().next().is_some_and(|ch| !ch.is_alphanumeric()) {
            return Some(after);
        }
    }
    None
}

fn take_time_unit(input: &str) -> Option<(f64, usize)> {
    let lower = input.to_lowercase();
    for (unit, scale) in TIME_UNITS {
        if lower.starts_with(unit) {
            let after = &lower[unit.len()..];
            if after.is_empty() || after.chars().next().is_some_and(|ch| !ch.is_alphanumeric()) {
                return Some((*scale, unit.len()));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_bake_minutes() {
        let step = parse_step_line("Bake uncovered for 45 min");
        assert_eq!(step.text, "Bake uncovered for 45 min");
        assert_eq!(step.timer_minutes, Some(45.0));
    }

    #[test]
    fn uses_longer_end_of_range() {
        let step = parse_step_line("Simmer 10-15 minutes");
        assert_eq!(step.timer_minutes, Some(15.0));

        let words = parse_step_line("Rest 10 to 12 min");
        assert_eq!(words.timer_minutes, Some(12.0));
    }

    #[test]
    fn converts_hours_to_minutes() {
        let step = parse_step_line("Cook 1 hour");
        assert_eq!(step.timer_minutes, Some(60.0));

        let half = parse_step_line("Bake 1.5 hours");
        assert_eq!(half.timer_minutes, Some(90.0));

        let range = parse_step_line("Roast 1-2 hours");
        assert_eq!(range.timer_minutes, Some(120.0));
    }

    #[test]
    fn ignores_numbers_that_are_not_durations() {
        let step = parse_step_line("Preheat oven to 350");
        assert_eq!(step.timer_minutes, None);
    }

    #[test]
    fn uses_the_first_duration() {
        let step = parse_step_line("Bake 45 min, then rest 10 min");
        assert_eq!(step.timer_minutes, Some(45.0));
    }
}
