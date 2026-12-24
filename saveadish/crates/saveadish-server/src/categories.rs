use crate::db::Db;
use crate::error::{ApiError, ApiResult};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};

const STARTERS: [(&str, bool, i64); 4] = [
    ("Meals", true, 0),
    ("Appetizers", false, 1),
    ("Sides", false, 2),
    ("Desserts", false, 3),
];

pub fn migrate(db: &Db) -> ApiResult<()> {
    {
        let conn = db.conn();
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS categories (
              id INTEGER PRIMARY KEY,
              org_id INTEGER NOT NULL REFERENCES orgs(id) ON DELETE CASCADE,
              name TEXT NOT NULL,
              meal_plan INTEGER NOT NULL DEFAULT 0,
              sort_order INTEGER NOT NULL DEFAULT 0,
              UNIQUE(org_id, name)
            );
            CREATE TABLE IF NOT EXISTS recipe_categories (
              recipe_id INTEGER NOT NULL REFERENCES recipes(id) ON DELETE CASCADE,
              category_id INTEGER NOT NULL REFERENCES categories(id) ON DELETE CASCADE,
              PRIMARY KEY (recipe_id, category_id)
            );
            "#,
        )?;
        let mut stmt = conn.prepare("SELECT id FROM orgs")?;
        let org_ids = stmt
            .query_map([], |row| row.get::<_, i64>(0))?
            .filter_map(Result::ok)
            .collect::<Vec<_>>();
        drop(stmt);
        for org_id in org_ids {
            seed_org(&conn, org_id)?;
        }
    }
    if db.setting("categories_binned")?.is_empty() {
        bin_uncategorized(db)?;
        db.set_setting("categories_binned", "1")?;
    }
    Ok(())
}

fn seed_org(conn: &rusqlite::Connection, org_id: i64) -> ApiResult<()> {
    for (name, meal_plan, sort_order) in STARTERS {
        conn.execute(
            "INSERT OR IGNORE INTO categories (org_id, name, meal_plan, sort_order) VALUES (?, ?, ?, ?)",
            params![org_id, name, if meal_plan { 1 } else { 0 }, sort_order],
        )?;
    }
    Ok(())
}

fn bin_uncategorized(db: &Db) -> ApiResult<()> {
    let recipes = {
        let conn = db.conn();
        let mut stmt = conn.prepare(
            "SELECT recipes.id, recipes.title, IFNULL(recipes.org_id, 0)
             FROM recipes
             WHERE recipes.id NOT IN (SELECT recipe_id FROM recipe_categories)",
        )?;
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            })?
            .filter_map(Result::ok)
            .collect::<Vec<_>>();
        rows
    };
    for (recipe_id, title, org_id) in recipes {
        if org_id == 0 {
            continue;
        }
        let name = guess_category(&title);
        let category_id = {
            let conn = db.conn();
            seed_org(&conn, org_id)?;
            conn.query_row(
                "SELECT id FROM categories WHERE org_id = ? AND name = ?",
                params![org_id, name],
                |row| row.get::<_, i64>(0),
            )?
        };
        db.conn().execute(
            "INSERT OR IGNORE INTO recipe_categories (recipe_id, category_id) VALUES (?, ?)",
            params![recipe_id, category_id],
        )?;
    }
    Ok(())
}

fn guess_category(title: &str) -> &'static str {
    let title = title.to_lowercase();
    if title.contains("dessert")
        || title.contains("cookie")
        || title.contains("cake")
        || title.contains("brownie")
        || title == "crack"
    {
        "Desserts"
    } else if title.contains("queso")
        || title.contains("pinwheel")
        || title.contains("bloomin")
        || title.contains("appetizer")
        || title.contains("dip")
    {
        "Appetizers"
    } else if title.contains("crouton") || title.contains("side") {
        "Sides"
    } else {
        "Meals"
    }
}

impl Db {
    pub fn seed_categories(&self, org_id: i64) -> ApiResult<()> {
        let conn = self.conn();
        seed_org(&conn, org_id)
    }

    pub fn list_categories_for(&self, user: &crate::db::User) -> ApiResult<Vec<Value>> {
        let org_ids = if user.role == "admin" {
            let conn = self.conn();
            let mut stmt = conn.prepare("SELECT id FROM orgs ORDER BY name")?;
            let ids = stmt
                .query_map([], |row| row.get::<_, i64>(0))?
                .filter_map(Result::ok)
                .collect::<Vec<_>>();
            ids
        } else {
            self.org_ids_for(user.id)?
        };
        let mut categories = Vec::new();
        for org_id in org_ids {
            categories.extend(self.list_categories(org_id)?);
        }
        Ok(categories)
    }

    pub fn list_categories(&self, org_id: i64) -> ApiResult<Vec<Value>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT id, org_id, name, meal_plan, sort_order
             FROM categories WHERE org_id = ?
             ORDER BY sort_order, name",
        )?;
        let rows = stmt.query_map(params![org_id], |row| {
            Ok(json!({
                "id": row.get::<_, i64>(0)?,
                "org_id": row.get::<_, i64>(1)?,
                "name": row.get::<_, String>(2)?,
                "meal_plan": row.get::<_, i64>(3)? != 0,
                "sort_order": row.get::<_, i64>(4)?,
            }))
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn recipe_categories(&self, recipe_id: i64) -> ApiResult<Vec<Value>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT categories.id, categories.org_id, categories.name, categories.meal_plan, categories.sort_order
             FROM recipe_categories
             JOIN categories ON categories.id = recipe_categories.category_id
             WHERE recipe_categories.recipe_id = ?
             ORDER BY categories.sort_order, categories.name",
        )?;
        let rows = stmt.query_map(params![recipe_id], |row| {
            Ok(json!({
                "id": row.get::<_, i64>(0)?,
                "org_id": row.get::<_, i64>(1)?,
                "name": row.get::<_, String>(2)?,
                "meal_plan": row.get::<_, i64>(3)? != 0,
                "sort_order": row.get::<_, i64>(4)?,
            }))
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn recipe_counts_as_meal(&self, recipe_id: i64) -> ApiResult<bool> {
        let categories = self.recipe_categories(recipe_id)?;
        Ok(categories.is_empty()
            || categories.iter().any(|item| {
                item.get("meal_plan")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
            }))
    }

    pub fn create_category(&self, org_id: i64, name: &str, meal_plan: bool) -> ApiResult<Value> {
        let name = clean_name(name)?;
        let conn = self.conn();
        let exists: Option<i64> = conn
            .query_row("SELECT id FROM orgs WHERE id = ?", params![org_id], |row| {
                row.get(0)
            })
            .optional()?;
        if exists.is_none() {
            return Err(ApiError::not_found(
                "That family unit is not on this server.",
            ));
        }
        let taken: Option<i64> = conn
            .query_row(
                "SELECT id FROM categories WHERE org_id = ? AND name = ?",
                params![org_id, name],
                |row| row.get(0),
            )
            .optional()?;
        if taken.is_some() {
            return Err(ApiError::conflict(
                "That category is already in this family unit.",
            ));
        }
        let sort_order: i64 = conn.query_row(
            "SELECT IFNULL(MAX(sort_order), -1) + 1 FROM categories WHERE org_id = ?",
            params![org_id],
            |row| row.get(0),
        )?;
        conn.execute(
            "INSERT INTO categories (org_id, name, meal_plan, sort_order) VALUES (?, ?, ?, ?)",
            params![org_id, name, if meal_plan { 1 } else { 0 }, sort_order],
        )?;
        let id = conn.last_insert_rowid();
        Ok(json!({
            "id": id,
            "org_id": org_id,
            "name": name,
            "meal_plan": meal_plan,
            "sort_order": sort_order,
        }))
    }

    pub fn update_category(
        &self,
        category_id: i64,
        name: Option<&str>,
        meal_plan: Option<bool>,
    ) -> ApiResult<Value> {
        let current = self.category(category_id)?;
        let org_id = current.get("org_id").and_then(Value::as_i64).unwrap_or(0);
        let next_name = match name {
            Some(name) => clean_name(name)?,
            None => current
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
        };
        let next_meal = meal_plan.unwrap_or_else(|| {
            current
                .get("meal_plan")
                .and_then(Value::as_bool)
                .unwrap_or(false)
        });
        let conn = self.conn();
        let taken: Option<i64> = conn
            .query_row(
                "SELECT id FROM categories WHERE org_id = ? AND name = ? AND id != ?",
                params![org_id, next_name, category_id],
                |row| row.get(0),
            )
            .optional()?;
        if taken.is_some() {
            return Err(ApiError::conflict(
                "That category is already in this family unit.",
            ));
        }
        conn.execute(
            "UPDATE categories SET name = ?, meal_plan = ? WHERE id = ?",
            params![next_name, if next_meal { 1 } else { 0 }, category_id],
        )?;
        drop(conn);
        self.category(category_id)
    }

    pub fn delete_category(&self, category_id: i64) -> ApiResult<()> {
        let changed = self
            .conn()
            .execute("DELETE FROM categories WHERE id = ?", params![category_id])?;
        if changed == 0 {
            return Err(ApiError::not_found(
                "That category is not in this family unit.",
            ));
        }
        Ok(())
    }

    pub fn category(&self, category_id: i64) -> ApiResult<Value> {
        let conn = self.conn();
        conn.query_row(
            "SELECT id, org_id, name, meal_plan, sort_order FROM categories WHERE id = ?",
            params![category_id],
            |row| {
                Ok(json!({
                    "id": row.get::<_, i64>(0)?,
                    "org_id": row.get::<_, i64>(1)?,
                    "name": row.get::<_, String>(2)?,
                    "meal_plan": row.get::<_, i64>(3)? != 0,
                    "sort_order": row.get::<_, i64>(4)?,
                }))
            },
        )
        .optional()?
        .ok_or_else(|| ApiError::not_found("That category is not in this family unit."))
    }

    pub fn set_recipe_categories(&self, recipe_id: i64, category_ids: &[i64]) -> ApiResult<()> {
        let org_id: Option<i64> = self
            .conn()
            .query_row(
                "SELECT org_id FROM recipes WHERE id = ?",
                params![recipe_id],
                |row| row.get(0),
            )
            .optional()?
            .flatten();
        let Some(org_id) = org_id else {
            return Err(ApiError::not_found("That recipe is not in the book."));
        };
        let mut unique = Vec::new();
        for category_id in category_ids {
            if unique.contains(category_id) {
                continue;
            }
            let category = self.category(*category_id)?;
            if category.get("org_id").and_then(Value::as_i64) != Some(org_id) {
                return Err(ApiError::bad_request(
                    "That category belongs to another family unit.",
                ));
            }
            unique.push(*category_id);
        }
        let conn = self.conn();
        conn.execute(
            "DELETE FROM recipe_categories WHERE recipe_id = ?",
            params![recipe_id],
        )?;
        for category_id in unique {
            conn.execute(
                "INSERT INTO recipe_categories (recipe_id, category_id) VALUES (?, ?)",
                params![recipe_id, category_id],
            )?;
        }
        Ok(())
    }

    pub fn category_ids_from_body(&self, data: &Value) -> Option<Vec<i64>> {
        if let Some(ids) = data.get("category_ids").and_then(Value::as_array) {
            return Some(ids.iter().filter_map(Value::as_i64).collect());
        }
        let names = data.get("categories").and_then(Value::as_array)?;
        let org_id = data.get("org_id").and_then(Value::as_i64);
        let mut ids = Vec::new();
        for name in names {
            let Some(name) = name.as_str().map(str::trim).filter(|item| !item.is_empty()) else {
                continue;
            };
            if let Some(org_id) = org_id {
                if let Ok(id) = self.conn().query_row(
                    "SELECT id FROM categories WHERE org_id = ? AND name = ?",
                    params![org_id, name],
                    |row| row.get::<_, i64>(0),
                ) {
                    ids.push(id);
                }
            }
        }
        Some(ids)
    }
}

fn clean_name(name: &str) -> ApiResult<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(ApiError::bad_request("Give the category a name."));
    }
    if name.len() > 40 {
        return Err(ApiError::bad_request("Keep the category name shorter."));
    }
    Ok(name.to_string())
}
