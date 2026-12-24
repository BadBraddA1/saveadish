//! Family-style ingredient line parsing and display.

use crate::amount::parse_amount_prefix;
use crate::Ingredient;

const UNITS: &[&str] = &[
    "tablespoons",
    "tablespoon",
    "teaspoons",
    "teaspoon",
    "milliliters",
    "millilitres",
    "milliliter",
    "millilitre",
    "kilograms",
    "kilogram",
    "packages",
    "package",
    "envelopes",
    "envelope",
    "containers",
    "container",
    "handfuls",
    "handful",
    "gallons",
    "gallon",
    "pounds",
    "pound",
    "ounces",
    "ounce",
    "liters",
    "litres",
    "liter",
    "litre",
    "quarts",
    "quart",
    "pints",
    "pint",
    "grams",
    "gram",
    "slices",
    "slice",
    "sticks",
    "stick",
    "cloves",
    "clove",
    "bunches",
    "bunch",
    "pinches",
    "pinch",
    "dashes",
    "dash",
    "sprigs",
    "sprig",
    "pieces",
    "piece",
    "packets",
    "packet",
    "squares",
    "square",
    "inches",
    "inch",
    "bottles",
    "bottle",
    "blocks",
    "block",
    "stalks",
    "stalk",
    "fillets",
    "fillet",
    "sheets",
    "sheet",
    "scoops",
    "scoop",
    "heads",
    "head",
    "drops",
    "drop",
    "bags",
    "bag",
    "boxes",
    "box",
    "jars",
    "jar",
    "cans",
    "can",
    "ears",
    "ear",
    "ribs",
    "rib",
    "cups",
    "cup",
    "c",
    "tablespoons",
    "tablespoon",
    "tbsp",
    "tbsps",
    "tbls",
    "tbl",
    "tbs",
    "tsp",
    "tsps",
    "lbs",
    "lb",
    "pkg",
    "pkgs",
    "oz",
    "kg",
    "ml",
    "pt",
    "qt",
    "gal",
    "g",
    "l",
];

impl Ingredient {
    /// Rebuild a clean line from structured fields, falling back to `original`.
    pub fn display_line(&self) -> String {
        if !self.original.trim().is_empty()
            && self.amount.trim().is_empty()
            && self.unit.trim().is_empty()
            && self.item.trim().is_empty()
        {
            return self.original.trim().to_string();
        }

        let mut parts = Vec::new();
        if !self.amount.trim().is_empty() {
            parts.push(self.amount.trim().to_string());
        }
        if !self.unit.trim().is_empty() {
            parts.push(self.unit.trim().to_string());
        }
        if !self.item.trim().is_empty() {
            parts.push(self.item.trim().to_string());
        }

        let mut line = parts.join(" ");
        if !self.prep.trim().is_empty() {
            if line.is_empty() {
                line = self.prep.trim().to_string();
            } else {
                line = format!("{line}, {}", self.prep.trim());
            }
        }
        if self.optional && !line.to_lowercase().contains("optional") {
            if line.is_empty() {
                line = "optional".to_string();
            } else {
                line = format!("{line} (optional)");
            }
        }
        if line.is_empty() {
            self.original.trim().to_string()
        } else {
            line
        }
    }
}

pub fn parse_ingredient_line(line: &str) -> Ingredient {
    let original = line.trim().to_string();
    let optional = original.to_lowercase().contains("optional");
    let working = strip_list_marker(&original);

    if let Some((amount, _, rest)) = parse_amount_prefix(working) {
        let mut rest = rest.trim_start();
        let mut prep_parts = Vec::new();
        let (without_parens, parens) = extract_parentheticals(rest);
        prep_parts.extend(parens);
        rest = without_parens.trim();

        let (unit, after_unit) = take_unit(rest);
        let mut item_src = after_unit.trim_start();
        if unit.is_some() {
            item_src = strip_leading_of(item_src);
        }

        let (item_raw, comma_prep) = split_comma_prep(item_src);
        if let Some(prep) = comma_prep {
            prep_parts.push(prep);
        }

        let item = clean_item(&item_raw, optional);
        let prep = clean_prep(&prep_parts, optional);

        return Ingredient {
            amount,
            unit: unit.unwrap_or_default(),
            item,
            prep,
            optional,
            original,
        };
    }

    Ingredient {
        amount: String::new(),
        unit: String::new(),
        item: item_without_amount(working, optional),
        prep: String::new(),
        optional,
        original,
    }
}

fn strip_list_marker(line: &str) -> &str {
    let trimmed = line.trim();
    let stripped = trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))
        .or_else(|| trimmed.strip_prefix("• "))
        .unwrap_or(trimmed);

    if let Some((digits, rest)) = stripped.split_once(['.', ')']) {
        if !digits.is_empty()
            && digits.chars().all(|ch| ch.is_ascii_digit())
            && rest.starts_with(' ')
        {
            return rest.trim_start();
        }
    }
    stripped
}

fn take_unit(input: &str) -> (Option<String>, &str) {
    let input = input.trim_start();
    if input.is_empty() {
        return (None, input);
    }

    let token_end = input
        .char_indices()
        .find(|(_, ch)| ch.is_whitespace() || *ch == ',' || *ch == '(')
        .map(|(idx, _)| idx)
        .unwrap_or(input.len());
    let token = &input[..token_end];
    let normalized = token.trim_end_matches('.').to_lowercase();
    if UNITS.iter().any(|unit| *unit == normalized) {
        (Some(normalized), &input[token_end..])
    } else {
        (None, input)
    }
}

fn strip_leading_of(input: &str) -> &str {
    let trimmed = input.trim_start();
    let lower = trimmed.to_lowercase();
    if lower == "of" {
        return "";
    }
    if let Some(rest) = lower.strip_prefix("of ") {
        let consumed = trimmed.len() - rest.len();
        return trimmed[consumed..].trim_start();
    }
    trimmed
}

fn extract_parentheticals(input: &str) -> (String, Vec<String>) {
    let mut kept = String::new();
    let mut notes = Vec::new();
    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '(' {
            let mut inner = String::new();
            let mut closed = false;
            for next in chars.by_ref() {
                if next == ')' {
                    closed = true;
                    break;
                }
                inner.push(next);
            }
            if closed {
                let note = inner.trim();
                if !note.is_empty() {
                    notes.push(note.to_string());
                }
            } else {
                kept.push('(');
                kept.push_str(&inner);
            }
        } else {
            kept.push(ch);
        }
    }

    (collapse_ws(&kept), notes)
}

fn split_comma_prep(input: &str) -> (String, Option<String>) {
    if let Some((item, prep)) = input.split_once(',') {
        let item = item.trim();
        let prep = prep.trim();
        if !item.is_empty() && !prep.is_empty() {
            return (item.to_string(), Some(prep.to_string()));
        }
    }
    (input.trim().to_string(), None)
}

fn clean_item(item: &str, optional: bool) -> String {
    let mut text = collapse_ws(item);
    if optional {
        text = strip_optional_words(&text);
    }
    text.trim_matches(|ch: char| ch == ',' || ch.is_whitespace())
        .to_string()
}

fn clean_prep(parts: &[String], optional: bool) -> String {
    let mut kept = Vec::new();
    for part in parts {
        let mut text = collapse_ws(part);
        if optional {
            text = strip_optional_words(&text);
        }
        let text = text
            .trim_matches(|ch: char| ch == ',' || ch.is_whitespace())
            .to_string();
        if !text.is_empty() {
            kept.push(text);
        }
    }
    kept.join(", ")
}

fn item_without_amount(line: &str, optional: bool) -> String {
    let mut text = line.trim().to_string();
    if optional {
        let stripped = strip_optional_markers(&text);
        if !stripped.is_empty() {
            text = stripped;
        }
    }
    text
}

fn strip_optional_markers(input: &str) -> String {
    let without_parens = strip_optional_parentheticals(input);
    let mut text = without_parens;
    let lower = text.to_lowercase();
    if let Some(idx) = lower.rfind(", optional") {
        text.replace_range(idx..idx + ", optional".len(), "");
    } else if let Some(idx) = lower.rfind(" optional") {
        if idx + " optional".len() == lower.len() {
            text.replace_range(idx.., "");
        }
    }
    collapse_ws(&text)
        .trim_matches(|ch: char| ch == ',' || ch.is_whitespace())
        .to_string()
}

fn strip_optional_parentheticals(input: &str) -> String {
    let mut out = String::new();
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '(' {
            let mut inner = String::new();
            let mut closed = false;
            for next in chars.by_ref() {
                if next == ')' {
                    closed = true;
                    break;
                }
                inner.push(next);
            }
            if closed && inner.trim().eq_ignore_ascii_case("optional") {
                continue;
            }
            out.push('(');
            out.push_str(&inner);
            if closed {
                out.push(')');
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn strip_optional_words(input: &str) -> String {
    let mut text = input.to_string();
    let lower = text.to_lowercase();
    if lower == "optional" {
        return String::new();
    }
    if let Some(idx) = lower.find("optional") {
        text.replace_range(idx..idx + "optional".len(), "");
    }
    collapse_ws(&text)
}

fn collapse_ws(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_evaporated_milk() {
        let ing = parse_ingredient_line("24 oz evaporated milk");
        assert_eq!(ing.amount, "24");
        assert_eq!(ing.unit, "oz");
        assert_eq!(ing.item, "evaporated milk");
        assert_eq!(ing.original, "24 oz evaporated milk");
        assert!(!ing.optional);
    }

    #[test]
    fn parses_cups_of_milk_and_keeps_item_case() {
        let ing = parse_ingredient_line("2 CUPS of MILK");
        assert_eq!(ing.amount, "2");
        assert_eq!(ing.unit, "cups");
        assert_eq!(ing.item, "MILK");
        assert_eq!(ing.original, "2 CUPS of MILK");
    }

    #[test]
    fn parses_mixed_and_simple_fractions() {
        let flour = parse_ingredient_line("1 1/2 cups flour");
        assert_eq!(flour.amount, "1 1/2");
        assert_eq!(flour.unit, "cups");
        assert_eq!(flour.item, "flour");

        let salt = parse_ingredient_line("1/2 tsp salt");
        assert_eq!(salt.amount, "1/2");
        assert_eq!(salt.unit, "tsp");
        assert_eq!(salt.item, "salt");
    }

    #[test]
    fn parses_unicode_fractions() {
        let half = parse_ingredient_line("½ tsp salt");
        assert_eq!(half.amount, "1/2");
        assert_eq!(half.unit, "tsp");
        assert_eq!(half.item, "salt");

        let quarter = parse_ingredient_line("¼ cup sugar");
        assert_eq!(quarter.amount, "1/4");
        assert_eq!(quarter.unit, "cup");
        assert_eq!(quarter.item, "sugar");

        let three = parse_ingredient_line("¾ cup milk");
        assert_eq!(three.amount, "3/4");
        assert_eq!(three.unit, "cup");
        assert_eq!(three.item, "milk");

        let mixed = parse_ingredient_line("1½ cups flour");
        assert_eq!(mixed.amount, "1 1/2");
        assert_eq!(mixed.unit, "cups");
        assert_eq!(mixed.item, "flour");
    }

    #[test]
    fn parses_can_with_drained_prep() {
        let ing = parse_ingredient_line("4 oz can diced green chiles (drained)");
        assert_eq!(ing.amount, "4");
        assert_eq!(ing.unit, "oz");
        assert!(
            ing.item == "diced green chiles" || ing.item == "can diced green chiles",
            "unexpected item: {}",
            ing.item
        );
        assert_eq!(ing.prep, "drained");
        assert_eq!(ing.original, "4 oz can diced green chiles (drained)");
    }

    #[test]
    fn keeps_sliced_jalapenos_without_amount() {
        let ing = parse_ingredient_line("Sliced jalapeños");
        assert!(ing.amount.is_empty());
        assert!(ing.unit.is_empty());
        assert_eq!(ing.item, "Sliced jalapeños");
        assert_eq!(ing.original, "Sliced jalapeños");
    }

    #[test]
    fn keeps_rough_tear_instruction_without_inventing_amount() {
        let ing = parse_ingredient_line("Rough tear it (or cut it)");
        assert!(ing.amount.is_empty());
        assert!(ing.unit.is_empty());
        assert_eq!(ing.item, "Rough tear it (or cut it)");
        assert_eq!(ing.original, "Rough tear it (or cut it)");
        assert!(ing.prep.is_empty());
    }

    #[test]
    fn marks_optional_when_line_contains_optional() {
        let ing = parse_ingredient_line("cilantro, optional");
        assert!(ing.optional);
        assert_eq!(ing.original, "cilantro, optional");

        let cheese = parse_ingredient_line("1/4 cup shredded cheese (optional)");
        assert!(cheese.optional);
        assert_eq!(cheese.amount, "1/4");
        assert_eq!(cheese.unit, "cup");
        assert_eq!(cheese.original, "1/4 cup shredded cheese (optional)");

        let shouted = parse_ingredient_line("Cilantro (OPTIONAL)");
        assert!(shouted.optional);
        assert_eq!(shouted.item, "Cilantro");
        assert_eq!(shouted.original, "Cilantro (OPTIONAL)");
    }

    #[test]
    fn stores_trimmed_original() {
        let ing = parse_ingredient_line("  24 oz evaporated milk  ");
        assert_eq!(ing.original, "24 oz evaporated milk");
    }

    #[test]
    fn parses_family_abbreviations_from_the_live_book() {
        let oil = parse_ingredient_line("1 C Vegetable Oil");
        assert_eq!(oil.amount, "1");
        assert_eq!(oil.unit, "c");
        assert_eq!(oil.item, "Vegetable Oil");

        let thyme = parse_ingredient_line("1 TBL Ground Thyme");
        assert_eq!(thyme.amount, "1");
        assert_eq!(thyme.unit, "tbl");
        assert_eq!(thyme.item, "Ground Thyme");
    }

    #[test]
    fn display_line_rebuilds_from_fields_and_falls_back() {
        let parsed = parse_ingredient_line("24 oz evaporated milk");
        assert_eq!(parsed.display_line(), "24 oz evaporated milk");

        let chiles = parse_ingredient_line("4 oz can diced green chiles (drained)");
        let displayed = chiles.display_line();
        assert!(displayed.contains("4 oz"));
        assert!(displayed.contains("diced green chiles"));
        assert!(displayed.contains("drained"));

        let fallback = Ingredient {
            amount: String::new(),
            unit: String::new(),
            item: String::new(),
            prep: String::new(),
            optional: false,
            original: "  keep me  ".to_string(),
        };
        assert_eq!(fallback.display_line(), "keep me");
    }
}
