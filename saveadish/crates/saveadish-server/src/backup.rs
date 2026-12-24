use crate::db::{now, Db};
use crate::error::ApiResult;
use serde_json::{json, Value};
use std::io::{Cursor, Write};
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

pub fn export_json(db: &Db) -> ApiResult<Value> {
    let mut recipes = Vec::new();
    for recipe in db.list_recipes("", "")? {
        let mut item = recipe;
        if let Some(obj) = item.as_object_mut() {
            obj.remove("raw_import");
        }
        recipes.push(item);
    }
    Ok(json!({
        "exported_at": now(),
        "recipes": recipes,
    }))
}

pub fn backup_zip(db: &Db) -> ApiResult<Vec<u8>> {
    db.checkpoint()?;
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut archive = ZipWriter::new(&mut cursor);
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        if db.config.db_path.exists() {
            archive
                .start_file("recipes.sqlite", options)
                .map_err(|err| crate::error::ApiError::internal(err.to_string()))?;
            archive
                .write_all(&std::fs::read(&db.config.db_path)?)
                .map_err(|err| crate::error::ApiError::internal(err.to_string()))?;
        }
        if db.config.photo_dir.exists() {
            for entry in std::fs::read_dir(&db.config.photo_dir)? {
                let entry = entry?;
                let path = entry.path();
                if path.extension().and_then(|ext| ext.to_str()) == Some("jpg") {
                    let name = format!(
                        "photos/{}",
                        path.file_name()
                            .and_then(|name| name.to_str())
                            .unwrap_or("photo.jpg")
                    );
                    archive
                        .start_file(name, options)
                        .map_err(|err| crate::error::ApiError::internal(err.to_string()))?;
                    archive
                        .write_all(&std::fs::read(&path)?)
                        .map_err(|err| crate::error::ApiError::internal(err.to_string()))?;
                }
            }
        }
        archive
            .start_file("recipes.json", options)
            .map_err(|err| crate::error::ApiError::internal(err.to_string()))?;
        archive
            .write_all(serde_json::to_string_pretty(&export_json(db)?)?.as_bytes())
            .map_err(|err| crate::error::ApiError::internal(err.to_string()))?;
        archive
            .finish()
            .map_err(|err| crate::error::ApiError::internal(err.to_string()))?;
    }
    Ok(cursor.into_inner())
}

pub fn printable(recipe: &Value) -> String {
    let title = escape(recipe.get("title").and_then(Value::as_str).unwrap_or(""));
    let servings = escape(recipe.get("servings").and_then(Value::as_str).unwrap_or(""));
    let total_time = escape(
        recipe
            .get("total_time")
            .and_then(Value::as_str)
            .unwrap_or(""),
    );
    let notes = escape(recipe.get("notes").and_then(Value::as_str).unwrap_or(""));
    let photo = recipe
        .get("photo_url")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .map(|url| format!("<img src=\"{}\" alt=\"\">", escape(url)))
        .unwrap_or_default();
    let source = recipe
        .get("source_url")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .map(|url| {
            format!(
                "<p>Source: <a href=\"{}\">{}</a></p>",
                escape(url),
                escape(url)
            )
        })
        .unwrap_or_default();
    let ingredients = line_items(recipe, "ingredient_lines", "ingredients");
    let steps = line_items(recipe, "step_lines", "steps");
    format!(
        r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <title>{title}</title>
  <style>
    body {{ font-family: Georgia, serif; max-width: 720px; margin: 40px auto; color: #1b1b1b; }}
    img {{ width: 100%; max-height: 360px; object-fit: cover; }}
    h1 {{ font-size: 36px; }}
    li {{ margin: 8px 0; font-size: 18px; }}
  </style>
</head>
<body>
  {photo}
  <h1>{title}</h1>
  <p>{servings} {total_time}</p>
  <h2>Ingredients</h2>
  <ul>{ingredients}</ul>
  <h2>Steps</h2>
  <ol>{steps}</ol>
  <p>{notes}</p>
  {source}
</body>
</html>
"#
    )
}

fn line_items(recipe: &Value, lines_key: &str, fallback_key: &str) -> String {
    if let Some(lines) = recipe.get(lines_key).and_then(Value::as_array) {
        return lines
            .iter()
            .filter_map(Value::as_str)
            .map(|value| format!("<li>{}</li>", escape(value)))
            .collect();
    }
    recipe
        .get(fallback_key)
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|item| {
                    let text = item
                        .as_str()
                        .map(str::to_string)
                        .or_else(|| item.get("text").and_then(Value::as_str).map(str::to_string))
                        .or_else(|| {
                            item.get("original")
                                .and_then(Value::as_str)
                                .map(str::to_string)
                        })
                        .unwrap_or_default();
                    format!("<li>{}</li>", escape(&text))
                })
                .collect::<String>()
        })
        .unwrap_or_default()
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
