//! Servings-count extraction from free-form serving labels.

pub fn parse_servings_count(servings: &str) -> Option<f64> {
    let trimmed = servings.trim();
    if trimmed.is_empty() {
        return None;
    }

    let start = trimmed
        .char_indices()
        .find(|(_, ch)| ch.is_ascii_digit())
        .map(|(idx, _)| idx)?;
    let rest = &trimmed[start..];
    let mut end = 0;
    let mut seen_dot = false;
    for (idx, ch) in rest.char_indices() {
        if ch.is_ascii_digit() {
            end = idx + ch.len_utf8();
            continue;
        }
        if ch == '.' && !seen_dot {
            let next = rest[idx + 1..].chars().next();
            if next.is_some_and(|n| n.is_ascii_digit()) {
                seen_dot = true;
                end = idx + ch.len_utf8();
                continue;
            }
        }
        break;
    }

    rest[..end].parse::<f64>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_first_servings_number() {
        assert_eq!(parse_servings_count("8"), Some(8.0));
        assert_eq!(parse_servings_count("8 servings"), Some(8.0));
        assert_eq!(parse_servings_count("Serves 4-6"), Some(4.0));
        assert_eq!(parse_servings_count(""), None);
        assert_eq!(parse_servings_count("serves many"), None);
    }
}
