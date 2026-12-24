use crate::config::GEMINI_MODEL;
use crate::db::Db;
use crate::parse_text::{draft_from_reader, extract_json_object};
use base64::Engine;
use reqwest::blocking::Client;
use saveadish_core::RecipeDraft;
use serde_json::{json, Value};
use std::time::Duration;

const PROMPT: &str = "You clean up a family recipe. Return only JSON with these keys: title, servings, prep_time, cook_time, total_time, ingredients, steps, notes, tags, warnings. ingredients and steps are arrays of short strings. Keep every amount that is actually present. If an amount is missing, do not invent one. Add a warning that says which amount is missing. Do not add ingredients that are not in the source. Tags are optional short words.";

pub struct ReaderConfig {
    pub provider: String,
    pub gemini_key: String,
    pub gemini_model: String,
    pub openai_key: String,
    pub openai_model: String,
    pub anthropic_key: String,
    pub anthropic_model: String,
    pub local_url: String,
    pub local_model: String,
    pub custom_url: String,
    pub custom_key: String,
    pub custom_model: String,
}

pub fn reader_config(db: &Db) -> ReaderConfig {
    let provider = db.setting("ai_provider").unwrap_or_default();
    ReaderConfig {
        provider: if provider.is_empty() {
            "gemini".into()
        } else {
            provider
        },
        gemini_key: db.setting("gemini_key").unwrap_or_default(),
        gemini_model: nonempty(db.setting("gemini_model").unwrap_or_default(), GEMINI_MODEL),
        openai_key: db.setting("openai_key").unwrap_or_default(),
        openai_model: nonempty(
            db.setting("openai_model").unwrap_or_default(),
            "gpt-4.1-mini",
        ),
        anthropic_key: db.setting("anthropic_key").unwrap_or_default(),
        anthropic_model: nonempty(
            db.setting("anthropic_model").unwrap_or_default(),
            "claude-sonnet-4-5",
        ),
        local_url: nonempty(
            db.setting("local_url").unwrap_or_default(),
            "http://127.0.0.1:11434",
        ),
        local_model: nonempty(db.setting("local_model").unwrap_or_default(), "llama3.2"),
        custom_url: db.setting("custom_url").unwrap_or_default(),
        custom_key: db.setting("custom_key").unwrap_or_default(),
        custom_model: db.setting("custom_model").unwrap_or_default(),
    }
}

pub fn reader_ready(config: &ReaderConfig) -> bool {
    match config.provider.as_str() {
        "none" => false,
        "gemini" => !config.gemini_key.is_empty(),
        "openai" => !config.openai_key.is_empty(),
        "anthropic" => !config.anthropic_key.is_empty(),
        "local" => !config.local_url.is_empty() && !config.local_model.is_empty(),
        "custom" => !config.custom_url.is_empty() && !config.custom_model.is_empty(),
        _ => false,
    }
}

pub fn read_recipe(
    db: &Db,
    text: &str,
    image: Option<&[u8]>,
    mime: &str,
    fallback: &RecipeDraft,
) -> Result<RecipeDraft, String> {
    let config = reader_config(db);
    if !reader_ready(&config) {
        return Err("No recipe reader is configured.".into());
    }
    let raw = match config.provider.as_str() {
        "gemini" => gemini(&config, text, image, mime)?,
        "openai" => openai_compatible(
            "https://api.openai.com/v1",
            &config.openai_key,
            &config.openai_model,
            text,
            image,
            mime,
        )?,
        "anthropic" => anthropic(&config, text, image, mime)?,
        "local" => openai_compatible(
            &format!("{}/v1", config.local_url.trim_end_matches('/')),
            "",
            &config.local_model,
            text,
            image,
            mime,
        )?,
        "custom" => openai_compatible(
            &config.custom_url,
            &config.custom_key,
            &config.custom_model,
            text,
            image,
            mime,
        )?,
        _ => return Err("No recipe reader is configured.".into()),
    };
    let parsed = extract_json_object(&raw)?;
    let mut draft = draft_from_reader(&parsed, fallback);
    draft.source_url = fallback.source_url.clone();
    draft.source_name = fallback.source_name.clone();
    draft.raw_import = fallback.raw_import.clone();
    draft.photo_name = fallback.photo_name.clone();
    Ok(draft)
}

fn gemini(
    config: &ReaderConfig,
    text: &str,
    image: Option<&[u8]>,
    mime: &str,
) -> Result<String, String> {
    let mut parts = vec![json!({"text": format!("{PROMPT}\n\nSource:\n{text}")})];
    if let Some(image) = image {
        parts.push(json!({
            "inlineData": {
                "mimeType": mime,
                "data": base64::engine::general_purpose::STANDARD.encode(image)
            }
        }));
    }
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent",
        config.gemini_model
    );
    let payload = json!({
        "contents": [{"role": "user", "parts": parts}],
        "generationConfig": {"temperature": 0.2, "responseMimeType": "application/json"}
    });
    let client = client(180)?;
    let response = client
        .post(url)
        .query(&[("key", config.gemini_key.as_str())])
        .json(&payload)
        .send()
        .map_err(|_| "Google's reader could not read this recipe.".to_string())?;
    if !response.status().is_success() {
        return Err("Google's reader could not read this recipe.".into());
    }
    let data: Value = response
        .json()
        .map_err(|_| "Google's reader could not read this recipe.".to_string())?;
    let chunks = data
        .pointer("/candidates/0/content/parts")
        .and_then(Value::as_array)
        .ok_or_else(|| "Google's reader could not read this recipe.".to_string())?;
    Ok(chunks
        .iter()
        .filter_map(|part| part.get("text").and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join(""))
}

fn openai_compatible(
    base: &str,
    key: &str,
    model: &str,
    text: &str,
    image: Option<&[u8]>,
    mime: &str,
) -> Result<String, String> {
    let mut content = vec![json!({"type": "text", "text": format!("{PROMPT}\n\nSource:\n{text}")})];
    if let Some(image) = image {
        content.push(json!({
            "type": "image_url",
            "image_url": {
                "url": format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(image))
            }
        }));
    }
    let payload = json!({
        "model": model,
        "temperature": 0.2,
        "response_format": {"type": "json_object"},
        "messages": [{"role": "user", "content": content}]
    });
    let client = client(180)?;
    let mut request = client
        .post(format!("{}/chat/completions", base.trim_end_matches('/')))
        .json(&payload);
    if !key.is_empty() {
        request = request.bearer_auth(key);
    }
    let response = request
        .send()
        .map_err(|_| "The chosen reader could not read this recipe.".to_string())?;
    if !response.status().is_success() {
        return Err("The chosen reader could not read this recipe.".into());
    }
    let data: Value = response
        .json()
        .map_err(|_| "The chosen reader could not read this recipe.".to_string())?;
    data.pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| "The chosen reader could not read this recipe.".to_string())
}

fn anthropic(
    config: &ReaderConfig,
    text: &str,
    image: Option<&[u8]>,
    mime: &str,
) -> Result<String, String> {
    let mut content = vec![json!({"type": "text", "text": format!("{PROMPT}\n\nSource:\n{text}")})];
    if let Some(image) = image {
        content.push(json!({
            "type": "image",
            "source": {
                "type": "base64",
                "media_type": mime,
                "data": base64::engine::general_purpose::STANDARD.encode(image)
            }
        }));
    }
    let payload = json!({
        "model": config.anthropic_model,
        "max_tokens": 4000,
        "temperature": 0.2,
        "messages": [{"role": "user", "content": content}]
    });
    let client = client(180)?;
    let response = client
        .post("https://api.anthropic.com/v1/messages")
        .header("x-api-key", &config.anthropic_key)
        .header("anthropic-version", "2023-06-01")
        .json(&payload)
        .send()
        .map_err(|_| "Anthropic could not read this recipe.".to_string())?;
    if !response.status().is_success() {
        return Err("Anthropic could not read this recipe.".into());
    }
    let data: Value = response
        .json()
        .map_err(|_| "Anthropic could not read this recipe.".to_string())?;
    Ok(data
        .get("content")
        .and_then(Value::as_array)
        .map(|parts| {
            parts
                .iter()
                .filter(|part| part.get("type").and_then(Value::as_str) == Some("text"))
                .filter_map(|part| part.get("text").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join("")
        })
        .unwrap_or_default())
}

fn client(seconds: u64) -> Result<Client, String> {
    Client::builder()
        .timeout(Duration::from_secs(seconds))
        .build()
        .map_err(|_| "The recipe reader could not start.".to_string())
}

fn nonempty(value: String, fallback: &str) -> String {
    if value.trim().is_empty() {
        fallback.to_string()
    } else {
        value
    }
}
