use regex::Regex;
use saveadish_core::{
    parse_ingredient_line, parse_servings_count, parse_step_line, Ingredient, RecipeDraft, Step,
};
use serde_json::{json, Value};
use std::sync::OnceLock;

pub fn heuristic_recipe(text: &str) -> RecipeDraft {
    let mut draft = RecipeDraft {
        raw_import: text.to_string(),
        ..RecipeDraft::default()
    };
    let lines = clean_lines(text);
    if lines.is_empty() {
        draft
            .warnings
            .push("There was no text to read. Type the recipe on the review screen.".into());
        return draft;
    }
    draft.title = lines[0].chars().take(140).collect();
    let mut section = "notes";
    let mut ingredients: Vec<String> = Vec::new();
    let mut steps: Vec<String> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    for line in lines.iter().skip(1) {
        if line.len() < 90 {
            if let Some(name) = heading_name(line) {
                section = if name.starts_with("ingredient") || name == "what you need" {
                    "ingredients"
                } else if matches!(
                    name.as_str(),
                    "directions" | "instructions" | "method" | "steps" | "preparation"
                ) {
                    "steps"
                } else {
                    "notes"
                };
                continue;
            }
        }
        let plain = strip_leading_marks(line);
        if (section == "ingredients" || section == "steps") && is_promo(&plain) {
            section = "notes";
        }
        match section {
            "ingredients" => ingredients.push(line.clone()),
            "steps" => steps.push(line.clone()),
            _ => notes.push(line.clone()),
        }
    }
    if ingredients.is_empty() && steps.is_empty() {
        if let Some(split_at) = lines
            .iter()
            .skip(1)
            .position(|line| starts_with_amount(line))
        {
            let rest = &lines[1..];
            let mut mode = "ingredients";
            for line in rest {
                if mode == "ingredients" && (starts_with_amount(line) || line.ends_with(',')) {
                    ingredients.push(line.clone());
                } else {
                    mode = "steps";
                    steps.push(line.clone());
                }
            }
            let _ = split_at;
            notes.clear();
        } else {
            notes = lines[1..].to_vec();
            draft.warnings.push(
                "The text did not separate ingredients and steps. Check both lists before saving."
                    .into(),
            );
        }
    }
    draft.ingredients = ingredients
        .iter()
        .map(|line| parse_ingredient_line(line))
        .collect();
    draft.steps = steps.iter().map(|line| parse_step_line(line)).collect();
    draft.notes = notes.join("\n");
    if draft.ingredients.is_empty() || draft.steps.is_empty() {
        draft
            .warnings
            .push("Some amounts or steps may be missing. Fill the gaps before saving.".into());
    }
    draft
}

pub fn normalize_draft(mut draft: RecipeDraft) -> RecipeDraft {
    if draft.servings_count.is_none() {
        draft.servings_count = parse_servings_count(&draft.servings);
    }
    if draft.servings_label.trim().is_empty() {
        draft.servings_label = servings_label(&draft.servings, draft.servings_count);
    }
    if draft.photo_name.trim().is_empty() {
        draft.photo_url.clear();
    } else {
        draft.photo_url = format!("/api/photos/{}", draft.photo_name);
    }
    if draft.title.trim().is_empty() {
        draft.warnings.push("Add a title before saving.".into());
    }
    if draft.ingredients.is_empty() || draft.steps.is_empty() {
        draft
            .warnings
            .push("Ingredients or steps are incomplete. Fill the gaps before saving.".into());
    }
    draft
}

pub fn draft_from_reader(data: &Value, fallback: &RecipeDraft) -> RecipeDraft {
    let mut draft = fallback.clone();
    for (key, slot) in [
        ("title", &mut draft.title),
        ("servings", &mut draft.servings),
        ("prep_time", &mut draft.prep_time),
        ("cook_time", &mut draft.cook_time),
        ("total_time", &mut draft.total_time),
        ("notes", &mut draft.notes),
    ] {
        let text = text_field(data.get(key));
        if !text.is_empty() {
            *slot = text;
        }
    }
    let ingredients = parse_ingredients_value(data.get("ingredients"));
    if !ingredients.is_empty() {
        draft.ingredients = ingredients;
    }
    let steps = parse_steps_value(data.get("steps"));
    if !steps.is_empty() {
        draft.steps = steps;
    }
    let tags = parse_tags_value(data.get("tags"));
    if !tags.is_empty() {
        draft.tags = tags;
    }
    if let Some(warnings) = data.get("warnings") {
        let extra = string_list(warnings);
        for warning in extra {
            if !draft.warnings.iter().any(|item| item == &warning) {
                draft.warnings.push(warning);
            }
        }
    }
    if draft.servings_count.is_none() {
        draft.servings_count = parse_servings_count(&draft.servings);
    }
    draft
}

pub fn extract_json_object(text: &str) -> Result<Value, String> {
    let mut text = text.trim().to_string();
    if text.starts_with("```") {
        text = text.trim_start_matches('`').to_string();
        if let Some(rest) = text.strip_prefix("json") {
            text = rest.to_string();
        }
        if let Some(end) = text.rfind("```") {
            text = text[..end].to_string();
        }
        text = text.trim().to_string();
    }
    let start = text
        .find('{')
        .ok_or_else(|| "The reader did not return a recipe.".to_string())?;
    let end = text
        .rfind('}')
        .ok_or_else(|| "The reader did not return a recipe.".to_string())?;
    if end < start {
        return Err("The reader did not return a recipe.".into());
    }
    let data: Value = serde_json::from_str(&text[start..=end])
        .map_err(|_| "The reader did not return a recipe.".to_string())?;
    if data.is_object() {
        Ok(data)
    } else {
        Err("The reader did not return a recipe.".into())
    }
}

fn text_field(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.trim().to_string(),
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| text_field(Some(item)))
            .filter(|item| !item.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

fn string_list(value: &Value) -> Vec<String> {
    match value {
        Value::String(text) => text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_string)
            .collect(),
        Value::Array(items) => items
            .iter()
            .map(|item| text_field(Some(item)))
            .filter(|item| !item.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

pub fn draft_to_value(draft: &RecipeDraft) -> Value {
    let ingredient_lines: Vec<String> = draft
        .ingredients
        .iter()
        .map(Ingredient::display_line)
        .collect();
    let step_lines: Vec<String> = draft.steps.iter().map(|step| step.text.clone()).collect();
    json!({
        "title": draft.title,
        "servings": draft.servings,
        "servings_count": draft.servings_count,
        "servings_label": draft.servings_label,
        "prep_time": draft.prep_time,
        "cook_time": draft.cook_time,
        "total_time": draft.total_time,
        "notes": draft.notes,
        "source_url": draft.source_url,
        "source_name": draft.source_name,
        "raw_import": draft.raw_import,
        "photo_name": draft.photo_name,
        "photo_url": draft.photo_url,
        "ingredients": draft.ingredients,
        "steps": draft.steps,
        "ingredient_lines": ingredient_lines,
        "step_lines": step_lines,
        "tags": draft.tags,
        "warnings": draft.warnings,
    })
}

pub fn parse_ingredients_value(value: Option<&Value>) -> Vec<Ingredient> {
    let Some(value) = value else {
        return Vec::new();
    };
    match value {
        Value::String(text) => text
            .lines()
            .filter_map(|line| coerce_ingredient_line(line))
            .collect(),
        Value::Array(items) => items.iter().filter_map(parse_ingredient_item).collect(),
        _ => Vec::new(),
    }
}

pub fn parse_steps_value(value: Option<&Value>) -> Vec<Step> {
    let Some(value) = value else {
        return Vec::new();
    };
    match value {
        Value::String(text) => text
            .lines()
            .filter_map(|line| coerce_step_line(line))
            .collect(),
        Value::Array(items) => items.iter().filter_map(parse_step_item).collect(),
        _ => Vec::new(),
    }
}

pub fn parse_tags_value(value: Option<&Value>) -> Vec<String> {
    let Some(value) = value else {
        return Vec::new();
    };
    match value {
        Value::String(text) => text
            .split(|ch| ch == ',' || ch == '\n')
            .map(|item| item.trim().to_lowercase())
            .filter(|item| !item.is_empty())
            .collect(),
        Value::Array(items) => items
            .iter()
            .filter_map(|item| item.as_str().map(|text| text.trim().to_lowercase()))
            .filter(|item| !item.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

pub fn servings_label(servings: &str, count: Option<f64>) -> String {
    let trimmed = servings.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let without_number = trimmed
        .trim_start_matches(|ch: char| ch.is_ascii_digit() || ch == '.' || ch == '/' || ch == ' ')
        .trim();
    if !without_number.is_empty() {
        without_number.to_string()
    } else if count.is_some() {
        "servings".into()
    } else {
        String::new()
    }
}

fn parse_ingredient_item(item: &Value) -> Option<Ingredient> {
    if let Some(text) = item.as_str() {
        return coerce_ingredient_line(text);
    }
    if item.is_object() {
        let mut ingredient: Ingredient = serde_json::from_value(item.clone()).ok()?;
        if ingredient.original.trim().is_empty() {
            if let Some(text) = item.get("text").and_then(Value::as_str) {
                ingredient.original = text.trim().to_string();
            }
        }
        return coerce_ingredient(ingredient);
    }
    None
}

fn parse_step_item(item: &Value) -> Option<Step> {
    if let Some(text) = item.as_str() {
        return coerce_step_line(text);
    }
    if item.is_object() {
        let mut step: Step = serde_json::from_value(item.clone()).ok()?;
        if step.text.trim().is_empty() {
            if let Some(text) = item.get("original").and_then(Value::as_str) {
                step.text = text.trim().to_string();
            }
        }
        return coerce_step(step);
    }
    None
}

fn coerce_ingredient_line(line: &str) -> Option<Ingredient> {
    let text = line.trim();
    if text.is_empty() {
        return None;
    }
    let mut ingredient = parse_ingredient_line(text);
    if ingredient.original.trim().is_empty() {
        ingredient.original = text.to_string();
    }
    Some(ingredient)
}

fn coerce_step_line(line: &str) -> Option<Step> {
    let text = line.trim();
    if text.is_empty() {
        return None;
    }
    let mut step = parse_step_line(text);
    if step.text.trim().is_empty() {
        step.text = text.to_string();
    }
    Some(step)
}

fn coerce_ingredient(mut ingredient: Ingredient) -> Option<Ingredient> {
    let empty_parts = ingredient.amount.trim().is_empty()
        && ingredient.unit.trim().is_empty()
        && ingredient.item.trim().is_empty();
    if empty_parts {
        let line = if !ingredient.original.trim().is_empty() {
            ingredient.original.trim().to_string()
        } else {
            ingredient.display_line()
        };
        if line.is_empty() {
            return None;
        }
        let parsed = parse_ingredient_line(&line);
        let optional = ingredient.optional || parsed.optional;
        ingredient = parsed;
        ingredient.optional = optional;
        if ingredient.original.trim().is_empty() {
            ingredient.original = line;
        }
    } else if ingredient.original.trim().is_empty() {
        ingredient.original = ingredient.display_line();
    }
    if ingredient.display_line().trim().is_empty() && ingredient.original.trim().is_empty() {
        None
    } else {
        Some(ingredient)
    }
}

fn coerce_step(mut step: Step) -> Option<Step> {
    let text = step.text.trim().to_string();
    if text.is_empty() {
        return None;
    }
    if step.timer_minutes.is_none() {
        let parsed = parse_step_line(&text);
        step.timer_minutes = parsed.timer_minutes;
    }
    step.text = text;
    Some(step)
}

fn clean_lines(text: &str) -> Vec<String> {
    text.lines()
        .map(|line| {
            line.trim_matches(|ch| ch == ' ' || ch == '\t' || ch == '-' || ch == '•' || ch == '*')
                .to_string()
        })
        .filter(|line| !line.is_empty())
        .collect()
}

fn heading_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?i)^[\W_]*?(ingredients?|ingredient list|what you need|directions|instructions|method|steps|preparation|notes)\b",
        )
        .expect("heading regex")
    })
}

fn heading_name(line: &str) -> Option<String> {
    heading_re()
        .captures(line)
        .and_then(|caps| caps.get(1).map(|item| item.as_str().to_lowercase()))
}

fn strip_leading_marks(line: &str) -> String {
    line.trim_start_matches(|ch: char| !ch.is_alphanumeric() && ch != '_')
        .to_string()
}

fn is_promo(plain: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"(?i)^(print this recipe|order my|always in my kitchen|fan mail|follow me)\b")
            .expect("promo regex")
    });
    re.is_match(plain)
}

fn starts_with_amount(line: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"^(\d|½|¼|¾|⅓|⅔)").expect("amount regex"));
    re.is_match(line)
}
