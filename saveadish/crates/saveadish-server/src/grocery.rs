use crate::db::{now, Db};
use crate::error::{ApiError, ApiResult};
use crate::plan;
use chrono::NaiveDate;
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use std::collections::HashSet;

const MAX_TEXT: usize = 240;
const MAX_QUANTITY: usize = 40;
const MAX_STORE: usize = 80;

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
    add_column(db, "quantity", "TEXT NOT NULL DEFAULT ''")?;
    add_column(db, "store", "TEXT NOT NULL DEFAULT ''")?;
    Ok(())
}

fn add_column(db: &Db, column: &str, decl: &str) -> ApiResult<()> {
    let conn = db.conn();
    let mut stmt = conn.prepare("PRAGMA table_info(grocery_items)")?;
    let names = stmt.query_map([], |row| row.get::<_, String>(1))?;
    for name in names {
        if name? == column {
            return Ok(());
        }
    }
    drop(stmt);
    conn.execute(
        &format!("ALTER TABLE grocery_items ADD COLUMN {column} {decl}"),
        [],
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

pub fn clean_quantity(text: &str) -> ApiResult<String> {
    clean_optional(text, MAX_QUANTITY, "Keep the amount shorter.")
}

pub fn clean_store(text: &str) -> ApiResult<String> {
    clean_optional(text, MAX_STORE, "Keep the store name shorter.")
}

fn clean_optional(text: &str, max: usize, too_long: &str) -> ApiResult<String> {
    let text = text.trim();
    if text.chars().count() > max {
        return Err(ApiError::bad_request(too_long));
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
            "SELECT id, org_id, text, checked, source, quantity, store, created_at, updated_at
             FROM grocery_items WHERE org_id = ? ORDER BY id",
        )?;
        let rows = stmt.query_map(params![org_id], item_from_row)?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn grocery_item(&self, item_id: i64) -> ApiResult<Value> {
        let conn = self.conn();
        conn.query_row(
            "SELECT id, org_id, text, checked, source, quantity, store, created_at, updated_at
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
        quantity: &str,
        store: &str,
    ) -> ApiResult<Value> {
        let text = clean_text(text)?;
        let quantity = clean_quantity(quantity)?;
        let store = clean_store(store)?;
        let stamp = now();
        let conn = self.conn();
        conn.execute(
            "INSERT INTO grocery_items (org_id, text, checked, source, quantity, store, created_by, created_at, updated_at)
             VALUES (?, ?, 0, ?, ?, ?, ?, ?, ?)",
            params![org_id, text, source.trim(), quantity, store, user_id, stamp, stamp],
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
        quantity: Option<&str>,
        store: Option<&str>,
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
        let next_quantity = match quantity {
            Some(value) => clean_quantity(value)?,
            None => current
                .get("quantity")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
        };
        let next_store = match store {
            Some(value) => clean_store(value)?,
            None => current
                .get("store")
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
            "UPDATE grocery_items SET text = ?, checked = ?, quantity = ?, store = ?, updated_at = ? WHERE id = ?",
            params![
                next_text,
                if next_checked { 1 } else { 0 },
                next_quantity,
                next_store,
                now(),
                item_id
            ],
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
        for (quantity, text) in week_items(&recipe) {
            let Ok(text) = clean_text(&text) else {
                continue;
            };
            let key = normalize(&text);
            if !seen_text.insert(key) {
                continue;
            }
            db.add_grocery(org_id, user_id, &text, &title, &quantity, "")?;
            added += 1;
        }
    }
    Ok((db.list_grocery(org_id)?, added))
}

fn week_items(recipe: &Value) -> Vec<(String, String)> {
    let ingredients = recipe
        .get("ingredients")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if !ingredients.is_empty() {
        return ingredients
            .iter()
            .filter_map(|ingredient| {
                let item = ingredient
                    .get("item")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                let prep = ingredient
                    .get("prep")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                let original = ingredient
                    .get("original")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                let text = if !item.is_empty() && !prep.is_empty() {
                    format!("{item}, {prep}")
                } else if !item.is_empty() {
                    item.to_string()
                } else if !original.is_empty() {
                    original.to_string()
                } else {
                    return None;
                };
                let amount = ingredient
                    .get("amount")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                let unit = ingredient
                    .get("unit")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                let quantity = [amount, unit]
                    .into_iter()
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ");
                Some((quantity, text))
            })
            .collect();
    }
    recipe
        .get("ingredient_lines")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|line| line.as_str().map(|text| (String::new(), text.to_string())))
        .collect()
}

fn item_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Value> {
    Ok(json!({
        "id": row.get::<_, i64>(0)?,
        "org_id": row.get::<_, i64>(1)?,
        "text": row.get::<_, String>(2)?,
        "checked": row.get::<_, i64>(3)? != 0,
        "source": row.get::<_, String>(4)?,
        "quantity": row.get::<_, String>(5)?,
        "store": row.get::<_, String>(6)?,
        "created_at": row.get::<_, String>(7)?,
        "updated_at": row.get::<_, String>(8)?,
    }))
}
