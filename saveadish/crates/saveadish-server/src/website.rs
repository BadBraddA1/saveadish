use crate::db::Db;
use crate::fetch::{fetch_html, fetch_image};
use crate::imports::save_image_bytes;
use crate::parse_text::{heuristic_recipe, normalize_draft};
use regex::Regex;
use saveadish_core::{parse_ingredient_line, parse_step_line, RecipeDraft};
use serde_json::Value;
use std::sync::OnceLock;
use url::Url;

const SOCIAL_HOSTS: [&str; 7] = [
    "tiktok.com",
    "instagram.com",
    "youtube.com",
    "youtu.be",
    "facebook.com",
    "fb.watch",
    "fb.com",
];

pub fn is_social(url: &str) -> bool {
    let host = Url::parse(url)
        .ok()
        .and_then(|parsed| parsed.host_str().map(|host| host.to_lowercase()))
        .unwrap_or_default();
    SOCIAL_HOSTS
        .iter()
        .any(|item| host == *item || host.ends_with(&format!(".{item}")))
}

pub fn import_website(db: &Db, url: &str) -> Result<RecipeDraft, String> {
    let (html, final_url) = fetch_html(url)?;
    let host = Url::parse(&final_url)
        .ok()
        .and_then(|parsed| parsed.host_str().map(str::to_string))
        .unwrap_or_default();
    let mut draft = recipe_from_html(&html).unwrap_or_else(|| {
        let text = visible_text(&html);
        let mut draft = heuristic_recipe(&text);
        if draft.title.trim().is_empty() {
            draft.title = page_title(&html);
        }
        draft.warnings.push(
            "This page did not include a recipe card, so the text was read as best it could. Check every line before saving.".into(),
        );
        draft
    });
    draft.source_url = final_url;
    draft.source_name = host;
    draft.raw_import = visible_text(&html).chars().take(20_000).collect();
    if draft.photo_name.is_empty() {
        if let Some(image_url) = recipe_image_url(&html) {
            match fetch_image(&image_url)
                .and_then(|bytes| save_image_bytes(db, &bytes).map_err(|err| err.detail))
            {
                Ok(name) => draft.photo_name = name,
                Err(_) => draft
                    .warnings
                    .push("The recipe photo could not be saved. You can add one later.".into()),
            }
        }
    }
    if draft.title.trim().is_empty() && draft.ingredients.is_empty() {
        return Err("That page did not include a recipe the importer could read.".into());
    }
    if draft.ingredients.is_empty() || draft.steps.is_empty() {
        draft
            .warnings
            .push("The website recipe was incomplete. Fill any gaps before saving.".into());
    }
    Ok(normalize_draft(draft))
}

pub fn recipe_from_html(html: &str) -> Option<RecipeDraft> {
    let mut recipes = Vec::new();
    for block in json_ld_blocks(html) {
        if let Ok(value) = serde_json::from_str::<Value>(&block) {
            collect_recipes(&value, &mut recipes);
        }
    }
    let recipe = recipes.into_iter().max_by_key(recipe_score)?;
    let mut draft = RecipeDraft {
        title: text_value(recipe.get("name")),
        servings: yield_text(recipe.get("recipeYield")),
        prep_time: duration_text(recipe.get("prepTime")),
        cook_time: duration_text(recipe.get("cookTime")),
        total_time: duration_text(recipe.get("totalTime")),
        notes: text_value(recipe.get("description")),
        ingredients: ingredient_lines(recipe.get("recipeIngredient"))
            .into_iter()
            .map(|line| parse_ingredient_line(&line))
            .collect(),
        steps: instruction_lines(recipe.get("recipeInstructions"))
            .into_iter()
            .map(|line| parse_step_line(&line))
            .collect(),
        tags: tag_list(&recipe),
        ..RecipeDraft::default()
    };
    if draft.title.is_empty() {
        draft.title = page_title(html);
    }
    if draft.title.is_empty() && draft.ingredients.is_empty() && draft.steps.is_empty() {
        None
    } else {
        Some(draft)
    }
}

fn recipe_score(recipe: &Value) -> usize {
    ingredient_lines(recipe.get("recipeIngredient")).len()
        + instruction_lines(recipe.get("recipeInstructions")).len()
        + usize::from(!text_value(recipe.get("name")).is_empty())
}

fn collect_recipes(value: &Value, out: &mut Vec<Value>) {
    match value {
        Value::Array(items) => {
            for item in items {
                collect_recipes(item, out);
            }
        }
        Value::Object(map) => {
            if is_recipe_type(map.get("@type")) {
                out.push(value.clone());
            }
            if let Some(graph) = map.get("@graph") {
                collect_recipes(graph, out);
            }
        }
        _ => {}
    }
}

fn is_recipe_type(value: Option<&Value>) -> bool {
    match value {
        Some(Value::String(text)) => {
            text.eq_ignore_ascii_case("Recipe") || text.ends_with("/Recipe")
        }
        Some(Value::Array(items)) => items.iter().any(|item| is_recipe_type(Some(item))),
        _ => false,
    }
}

fn json_ld_blocks(html: &str) -> Vec<String> {
    let re = script_re();
    re.captures_iter(html)
        .filter_map(|caps| {
            let tag = caps.get(0)?.as_str();
            if !tag.to_lowercase().contains("ld+json") {
                return None;
            }
            let body = caps.get(1)?.as_str().trim();
            let body = body
                .trim_start_matches("<!--")
                .trim_end_matches("-->")
                .trim();
            if body.is_empty() {
                None
            } else {
                Some(decode_entities(body))
            }
        })
        .collect()
}

fn script_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?is)<script\b[^>]*>(.*?)</script>").expect("script regex"))
}

fn ingredient_lines(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::String(text)) => text
            .lines()
            .map(clean_line)
            .filter(|line| !line.is_empty())
            .collect(),
        Some(Value::Array(items)) => items
            .iter()
            .flat_map(|item| ingredient_lines(Some(item)))
            .collect(),
        Some(Value::Object(map)) => {
            let text = text_value(map.get("text").or_else(|| map.get("name")));
            if text.is_empty() {
                Vec::new()
            } else {
                vec![text]
            }
        }
        _ => Vec::new(),
    }
}

fn instruction_lines(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::String(text)) => split_steps(&clean_line(text)),
        Some(Value::Array(items)) => items
            .iter()
            .flat_map(|item| instruction_lines(Some(item)))
            .collect(),
        Some(Value::Object(map)) => {
            if let Some(items) = map.get("itemListElement") {
                return instruction_lines(Some(items));
            }
            let text = text_value(map.get("text").or_else(|| map.get("name")));
            split_steps(&text)
        }
        _ => Vec::new(),
    }
}

fn split_steps(text: &str) -> Vec<String> {
    let lines: Vec<String> = text
        .lines()
        .map(clean_line)
        .filter(|line| !line.is_empty())
        .collect();
    if lines.len() > 1 {
        lines
    } else if text.trim().is_empty() {
        Vec::new()
    } else {
        vec![text.trim().to_string()]
    }
}

fn yield_text(value: Option<&Value>) -> String {
    match value {
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| text_value(Some(item)))
            .find(|item| !item.is_empty())
            .unwrap_or_default(),
        other => text_value(other),
    }
}

fn duration_text(value: Option<&Value>) -> String {
    let raw = text_value(value);
    if raw.is_empty() {
        return String::new();
    }
    iso_duration(&raw).unwrap_or(raw)
}

fn iso_duration(raw: &str) -> Option<String> {
    let re = duration_re();
    let caps = re.captures(raw.trim())?;
    let hours: u32 = caps
        .name("h")
        .map(|item| item.as_str().parse().unwrap_or(0))
        .unwrap_or(0);
    let minutes: u32 = caps
        .name("m")
        .map(|item| item.as_str().parse().unwrap_or(0))
        .unwrap_or(0);
    if hours == 0 && minutes == 0 {
        return None;
    }
    let mut parts = Vec::new();
    if hours > 0 {
        parts.push(if hours == 1 {
            "1 hr".into()
        } else {
            format!("{hours} hr")
        });
    }
    if minutes > 0 {
        parts.push(format!("{minutes} min"));
    }
    Some(parts.join(" "))
}

fn duration_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)^P(?:\d+D)?T?(?:(?P<h>\d+)H)?(?:(?P<m>\d+)M)?(?:\d+S)?$")
            .expect("duration regex")
    })
}

fn tag_list(recipe: &Value) -> Vec<String> {
    let mut tags = Vec::new();
    for key in ["recipeCategory", "recipeCuisine", "keywords"] {
        for item in text_value(recipe.get(key)).split(|ch| ch == ',' || ch == ';') {
            let tag = item.trim().to_lowercase();
            if !tag.is_empty() && !tags.contains(&tag) {
                tags.push(tag);
            }
        }
    }
    tags
}

pub fn recipe_image_url(html: &str) -> Option<String> {
    for block in json_ld_blocks(html) {
        if let Ok(value) = serde_json::from_str::<Value>(&block) {
            let mut recipes = Vec::new();
            collect_recipes(&value, &mut recipes);
            for recipe in recipes {
                if let Some(url) = image_url(recipe.get("image")) {
                    return Some(url);
                }
            }
        }
    }
    og_image(html)
}

fn image_url(value: Option<&Value>) -> Option<String> {
    match value {
        Some(Value::String(text)) if text.starts_with("http") => Some(text.trim().to_string()),
        Some(Value::Array(items)) => items.iter().find_map(|item| image_url(Some(item))),
        Some(Value::Object(map)) => image_url(map.get("url").or_else(|| map.get("contentUrl"))),
        _ => None,
    }
}

fn og_image(html: &str) -> Option<String> {
    let re = og_re();
    re.captures(html)
        .and_then(|caps| caps.get(1).map(|item| decode_entities(item.as_str())))
        .filter(|url| url.starts_with("http"))
}

fn og_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?is)<meta[^>]+property=["']og:image["'][^>]+content=["']([^"']+)["']"#)
            .expect("og image regex")
    })
}

fn page_title(html: &str) -> String {
    let re = title_re();
    re.captures(html)
        .and_then(|caps| caps.get(1).map(|item| clean_line(item.as_str())))
        .unwrap_or_default()
}

fn title_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?is)<title[^>]*>(.*?)</title>").expect("title regex"))
}

pub fn visible_text(html: &str) -> String {
    let without_scripts = script_strip_re().replace_all(html, " ");
    let without_styles = style_strip_re().replace_all(&without_scripts, " ");
    let with_breaks = break_re().replace_all(&without_styles, "\n");
    let stripped = tag_re().replace_all(&with_breaks, " ");
    decode_entities(&stripped)
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn script_strip_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?is)<script\b[^>]*>.*?</script>").expect("script strip"))
}

fn style_strip_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?is)<style\b[^>]*>.*?</style>").expect("style strip"))
}

fn break_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)</?(p|div|br|li|h[1-6]|tr|section|article)[^>]*>").expect("break regex")
    })
}

fn tag_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?is)<[^>]+>").expect("tag regex"))
}

fn text_value(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => clean_line(text),
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| text_value(Some(item)))
            .filter(|item| !item.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        Some(Value::Object(map)) => text_value(map.get("text").or_else(|| map.get("name"))),
        _ => String::new(),
    }
}

fn clean_line(text: &str) -> String {
    decode_entities(&tag_re().replace_all(text, " "))
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn decode_entities(text: &str) -> String {
    let mut out = text
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">");
    let re = numeric_entity_re();
    out = re
        .replace_all(&out, |caps: &regex::Captures| {
            let raw = caps.get(1).map(|item| item.as_str()).unwrap_or("");
            let value = if let Some(hex) = raw.strip_prefix('x').or_else(|| raw.strip_prefix('X')) {
                u32::from_str_radix(hex, 16).ok()
            } else {
                raw.parse().ok()
            };
            value
                .and_then(char::from_u32)
                .map(|ch| ch.to_string())
                .unwrap_or_default()
        })
        .into_owned();
    out
}

fn numeric_entity_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"&#(x?[0-9A-Fa-f]+);").expect("entity regex"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_json_ld_recipe() {
        let html = r#"
        <html><head><title>Ignore</title>
        <script type="application/ld+json">
        {"@type":"Recipe","name":"Tomato soup","recipeYield":"4 servings",
         "prepTime":"PT10M","cookTime":"PT25M",
         "recipeIngredient":["2 cups tomatoes","1 cup water"],
         "recipeInstructions":[{"@type":"HowToStep","text":"Simmer the tomatoes for 20 min."},{"@type":"HowToStep","text":"Serve hot."}]}
        </script></head><body></body></html>
        "#;
        let draft = recipe_from_html(html).expect("recipe");
        assert_eq!(draft.title, "Tomato soup");
        assert_eq!(draft.servings, "4 servings");
        assert_eq!(draft.prep_time, "10 min");
        assert_eq!(draft.cook_time, "25 min");
        assert_eq!(draft.ingredients.len(), 2);
        assert_eq!(draft.steps.len(), 2);
        assert_eq!(draft.steps[0].timer_minutes, Some(20.0));
    }

    #[test]
    fn reads_graph_recipe() {
        let html = r#"
        <script type="application/ld+json">
        {"@graph":[{"@type":"WebSite","name":"Kitchen"},{"@type":"Recipe","name":"Pancakes","recipeIngredient":["1 cup flour"],"recipeInstructions":["Mix.","Cook."]}]}
        </script>
        "#;
        let draft = recipe_from_html(html).expect("recipe");
        assert_eq!(draft.title, "Pancakes");
        assert_eq!(draft.steps.len(), 2);
    }
}
