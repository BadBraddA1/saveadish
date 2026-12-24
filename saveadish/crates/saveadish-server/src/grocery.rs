use crate::db::{now, Db};
use crate::error::{ApiError, ApiResult};
use crate::plan;
use chrono::NaiveDate;
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use std::collections::HashSet;

const MAX_TEXT: usize = 240;

pub fn migrate(db: &Db) -> ApiResult<()> {
    db.conn().execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS grocery_items (
          id INTEGER PRIMARY KEY,
          org_id INTEGER NOT NULL REFERENCES orgs(id) ON DELETE CASCADE,
          text TEXT NOT NULL,
          checked INTEGER NOT NULL DEFAULT 0,
          source TEXT NOT NULL DEFAULT '',
          created_by INTEGER REFERENCES users(id),
          created_at TEXT NOT NULL,
          updated_at TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS grocery_items_org ON grocery_items (org_id, id);
        "#,
    )?;
    Ok(())
}

pub fn clean_text(text: &str) -> ApiResult<String> {
    let text = text.trim();
    if text.is_empty() {
        return Err(ApiError::bad_request("Type an item to add."));
    }
    if text.chars().count() > MAX_TEXT {
        return Err(ApiError::bad_request("Keep each list item shorter."));
    }
    Ok(text.to_string())
}

fn normalize(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

impl Db {
    pub fn list_grocery(&self, org_id: i64) -> ApiResult<Vec<Value>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT id, org_id, text, checked, source, created_at, updated_at
             FROM grocery_items WHERE org_id = ? ORDER BY id",
        )?;
        let rows = stmt.query_map(params![org_id], item_from_row)?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn grocery_item(&self, item_id: i64) -> ApiResult<Value> {
        let conn = self.conn();
        conn.query_row(
            "SELECT id, org_id, text, checked, source, created_at, updated_at
             FROM grocery_items WHERE id = ?",
            params![item_id],
            item_from_row,
        )
        .optional()?
        .ok_or_else(|| ApiError::not_found("That list item is gone."))
    }

    pub fn add_grocery(
        &self,
        org_id: i64,
        user_id: i64,
        text: &str,
        source: &str,
    ) -> ApiResult<Value> {
        let text = clean_text(text)?;
        let stamp = now();
        let conn = self.conn();
        conn.execute(
            "INSERT INTO grocery_items (org_id, text, checked, source, created_by, created_at, updated_at)
             VALUES (?, ?, 0, ?, ?, ?, ?)",
            params![org_id, text, source.trim(), user_id, stamp, stamp],
        )?;
        let id = conn.last_insert_rowid();
        drop(conn);
        self.grocery_item(id)
    }

    pub fn update_grocery(
        &self,
        item_id: i64,
        text: Option<&str>,
        checked: Option<bool>,
    ) -> ApiResult<Value> {
        let current = self.grocery_item(item_id)?;
        let next_text = match text {
            Some(value) => clean_text(value)?,
            None => current
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
        };
        let next_checked = checked.unwrap_or_else(|| {
            current
                .get("checked")
                .and_then(Value::as_bool)
                .unwrap_or(false)
        });
        self.conn().execute(
            "UPDATE grocery_items SET text = ?, checked = ?, updated_at = ? WHERE id = ?",
            params![next_text, if next_checked { 1 } else { 0 }, now(), item_id],
        )?;
        self.grocery_item(item_id)
    }

    pub fn delete_grocery(&self, item_id: i64) -> ApiResult<()> {
        let changed = self
            .conn()
            .execute("DELETE FROM grocery_items WHERE id = ?", params![item_id])?;
        if changed == 0 {
            return Err(ApiError::not_found("That list item is gone."));
        }
        Ok(())
    }

    pub fn clear_checked_grocery(&self, org_id: i64) -> ApiResult<i64> {
        let changed = self.conn().execute(
            "DELETE FROM grocery_items WHERE org_id = ? AND checked = 1",
            params![org_id],
        )?;
        Ok(changed as i64)
    }

    fn grocery_texts(&self, org_id: i64) -> ApiResult<HashSet<String>> {
        let conn = self.conn();
        let mut stmt = conn.prepare("SELECT text FROM grocery_items WHERE org_id = ?")?;
        let rows = stmt.query_map(params![org_id], |row| row.get::<_, String>(0))?;
        Ok(rows.filter_map(Result::ok).map(|text| normalize(&text)).collect())
    }
}

pub fn add_from_week(
    db: &Db,
    org_id: i64,
    user_id: i64,
    start: NaiveDate,
) -> ApiResult<(Vec<Value>, i64)> {
    let start = plan::week_start(start);
    let week = start.format("%Y-%m-%d").to_string();
    let mut seen_recipes = HashSet::new();
    let mut seen_text = db.grocery_texts(org_id)?;
    let mut added = 0i64;
    for recipe_id in db.planned_recipe_ids(org_id, &week)? {
        if !seen_recipes.insert(recipe_id) {
            continue;
        }
        let Some(recipe) = db.get_recipe(recipe_id)? else {
            continue;
        };
        let title = recipe
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let lines = recipe
            .get("ingredient_lines")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for line in lines {
            let Some(text) = line.as_str() else {
                continue;
            };
            let Ok(text) = clean_text(text) else {
                continue;
            };
            let key = normalize(&text);
            if !seen_text.insert(key) {
                continue;
            }
            db.add_grocery(org_id, user_id, &text, &title)?;
            added += 1;
        }
    }
    Ok((db.list_grocery(org_id)?, added))
}

fn item_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Value> {
    Ok(json!({
        "id": row.get::<_, i64>(0)?,
        "org_id": row.get::<_, i64>(1)?,
        "text": row.get::<_, String>(2)?,
        "checked": row.get::<_, i64>(3)? != 0,
        "source": row.get::<_, String>(4)?,
        "created_at": row.get::<_, String>(5)?,
        "updated_at": row.get::<_, String>(6)?,
    }))
}
