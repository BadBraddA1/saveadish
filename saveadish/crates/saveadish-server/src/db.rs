use crate::auth::{hash_password, import_id, invite_token, session_token, verify_password};
use crate::config::{ensure_dirs, Config, SESSION_DAYS};
use crate::error::{ApiError, ApiResult};
use crate::parse_text::{
    parse_ingredients_value, parse_steps_value, parse_tags_value, servings_label,
};
use chrono::{Duration, Local, SecondsFormat, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use saveadish_core::{
    parse_ingredient_line, parse_servings_count, parse_step_line, scale_amount, Ingredient, Step,
};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct Db {
    inner: Arc<Mutex<Connection>>,
    pub config: Config,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct User {
    pub id: i64,
    pub username: String,
    pub display_name: String,
    pub role: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
}

#[derive(Clone, Debug)]
pub struct InviteRecord {
    pub spent: bool,
    pub expires_at: String,
    pub used_by: Option<i64>,
    pub kind: String,
    pub display_name: String,
    pub username: String,
    pub user_id: Option<i64>,
    pub org_id: Option<i64>,
}

impl Db {
    pub fn open(config: Config) -> ApiResult<Self> {
        ensure_dirs(&config)?;
        let conn = Connection::open(&config.db_path)?;
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;",
        )?;
        let db = Self {
            inner: Arc::new(Mutex::new(conn)),
            config,
        };
        db.init()?;
        Ok(db)
    }

    pub(crate) fn conn(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.inner.lock().expect("sqlite mutex")
    }

    pub fn init(&self) -> ApiResult<()> {
        let conn = self.conn();
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS users (
              id INTEGER PRIMARY KEY,
              username TEXT NOT NULL UNIQUE,
              display_name TEXT NOT NULL,
              password_hash TEXT NOT NULL,
              role TEXT NOT NULL DEFAULT 'member',
              created_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS sessions (
              token TEXT PRIMARY KEY,
              user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
              created_at TEXT NOT NULL,
              expires_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS recipes (
              id INTEGER PRIMARY KEY,
              title TEXT NOT NULL,
              servings TEXT NOT NULL DEFAULT '',
              prep_time TEXT NOT NULL DEFAULT '',
              cook_time TEXT NOT NULL DEFAULT '',
              total_time TEXT NOT NULL DEFAULT '',
              notes TEXT NOT NULL DEFAULT '',
              source_url TEXT NOT NULL DEFAULT '',
              source_name TEXT NOT NULL DEFAULT '',
              raw_import TEXT NOT NULL DEFAULT '',
              photo_name TEXT NOT NULL DEFAULT '',
              created_by INTEGER REFERENCES users(id),
              created_at TEXT NOT NULL,
              updated_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS ingredients (
              id INTEGER PRIMARY KEY,
              recipe_id INTEGER NOT NULL REFERENCES recipes(id) ON DELETE CASCADE,
              position INTEGER NOT NULL,
              text TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS steps (
              id INTEGER PRIMARY KEY,
              recipe_id INTEGER NOT NULL REFERENCES recipes(id) ON DELETE CASCADE,
              position INTEGER NOT NULL,
              text TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS tags (
              id INTEGER PRIMARY KEY,
              name TEXT NOT NULL UNIQUE
            );
            CREATE TABLE IF NOT EXISTS recipe_tags (
              recipe_id INTEGER NOT NULL REFERENCES recipes(id) ON DELETE CASCADE,
              tag_id INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
              PRIMARY KEY (recipe_id, tag_id)
            );
            CREATE TABLE IF NOT EXISTS imports (
              id TEXT PRIMARY KEY,
              user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
              kind TEXT NOT NULL,
              status TEXT NOT NULL,
              progress TEXT NOT NULL DEFAULT '',
              error TEXT NOT NULL DEFAULT '',
              draft_json TEXT NOT NULL DEFAULT '',
              created_at TEXT NOT NULL,
              updated_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS settings (
              key TEXT PRIMARY KEY,
              value TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS invites (
              token TEXT PRIMARY KEY,
              created_by INTEGER NOT NULL REFERENCES users(id),
              created_at TEXT NOT NULL,
              expires_at TEXT NOT NULL,
              used_by INTEGER REFERENCES users(id)
            );
            CREATE TABLE IF NOT EXISTS cooks (
              id INTEGER PRIMARY KEY,
              recipe_id INTEGER NOT NULL REFERENCES recipes(id) ON DELETE CASCADE,
              user_id INTEGER REFERENCES users(id),
              cooked_on TEXT NOT NULL,
              created_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS meal_slots (
              week_start TEXT NOT NULL,
              day INTEGER NOT NULL,
              recipe_id INTEGER REFERENCES recipes(id) ON DELETE SET NULL,
              PRIMARY KEY (week_start, day)
            );
            "#,
        )?;
        add_column(&conn, "recipes", "servings_count", "REAL")?;
        add_column(&conn, "recipes", "servings_label", "TEXT")?;
        add_column(&conn, "ingredients", "amount", "TEXT")?;
        add_column(&conn, "ingredients", "unit", "TEXT")?;
        add_column(&conn, "ingredients", "item", "TEXT")?;
        add_column(&conn, "ingredients", "prep", "TEXT")?;
        add_column(
            &conn,
            "ingredients",
            "optional",
            "INTEGER NOT NULL DEFAULT 0",
        )?;
        add_column(&conn, "ingredients", "original", "TEXT")?;
        add_column(&conn, "steps", "timer_minutes", "REAL")?;
        migrate_structured(&conn)?;
        drop(conn);
        crate::orgs::migrate(self)?;
        crate::categories::migrate(self)?;
        crate::grocery::migrate(self)?;
        self.migrate_invites()?;
        Ok(())
    }

    pub fn user_count(&self) -> ApiResult<i64> {
        let conn = self.conn();
        let n: i64 = conn.query_row("SELECT COUNT(*) FROM users", [], |row| row.get(0))?;
        Ok(n)
    }

    pub fn create_user(
        &self,
        username: &str,
        display_name: &str,
        password: &str,
        role: &str,
    ) -> ApiResult<User> {
        let username = username.trim().to_lowercase();
        if username.is_empty() || password.is_empty() {
            return Err(ApiError::bad_request(
                "A username and password are required.",
            ));
        }
        if password.len() < 8 {
            return Err(ApiError::bad_request(
                "Use a password of at least 8 characters.",
            ));
        }
        let display = if display_name.trim().is_empty() {
            username.clone()
        } else {
            display_name.trim().to_string()
        };
        let conn = self.conn();
        let result = conn.execute(
            "INSERT INTO users (username, display_name, password_hash, role, created_at) VALUES (?, ?, ?, ?, ?)",
            params![username, display, hash_password(password), role, now()],
        );
        match result {
            Ok(_) => {
                let id = conn.last_insert_rowid();
                drop(conn);
                self.get_user(id)?
                    .ok_or_else(|| ApiError::internal("The new account could not be loaded."))
            }
            Err(rusqlite::Error::SqliteFailure(err, _))
                if err.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                Err(ApiError::bad_request("That username is already taken."))
            }
            Err(err) => Err(err.into()),
        }
    }

    pub fn get_user(&self, user_id: i64) -> ApiResult<Option<User>> {
        let conn = self.conn();
        let user = conn
            .query_row(
                "SELECT id, username, display_name, role, created_at FROM users WHERE id = ?",
                params![user_id],
                |row| {
                    Ok(User {
                        id: row.get(0)?,
                        username: row.get(1)?,
                        display_name: row.get(2)?,
                        role: row.get(3)?,
                        created_at: Some(row.get(4)?),
                    })
                },
            )
            .optional()?;
        Ok(user)
    }

    pub fn get_user_by_username(&self, username: &str) -> ApiResult<Option<(User, String)>> {
        let conn = self.conn();
        let row = conn
            .query_row(
                "SELECT id, username, display_name, role, created_at, password_hash FROM users WHERE username = ?",
                params![username.trim().to_lowercase()],
                |row| {
                    Ok((
                        User {
                            id: row.get(0)?,
                            username: row.get(1)?,
                            display_name: row.get(2)?,
                            role: row.get(3)?,
                            created_at: Some(row.get(4)?),
                        },
                        row.get::<_, String>(5)?,
                    ))
                },
            )
            .optional()?;
        Ok(row)
    }

    pub fn verify_login(&self, username: &str, password: &str) -> ApiResult<Option<User>> {
        match self.get_user_by_username(username)? {
            Some((user, hash)) if verify_password(password, &hash) => {
                if self.user_disabled(user.id)? {
                    return Ok(None);
                }
                Ok(Some(user))
            }
            _ => Ok(None),
        }
    }

    pub fn list_users(&self) -> ApiResult<Vec<User>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT id, username, display_name, role, created_at FROM users ORDER BY display_name",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(User {
                id: row.get(0)?,
                username: row.get(1)?,
                display_name: row.get(2)?,
                role: row.get(3)?,
                created_at: Some(row.get(4)?),
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn create_session(&self, user_id: i64) -> ApiResult<String> {
        let token = session_token();
        let created = Utc::now();
        let expires = created + Duration::days(SESSION_DAYS);
        let conn = self.conn();
        conn.execute(
            "INSERT INTO sessions (token, user_id, created_at, expires_at) VALUES (?, ?, ?, ?)",
            params![token, user_id, stamp(created), stamp(expires)],
        )?;
        Ok(token)
    }

    pub fn session_user(&self, token: Option<&str>) -> ApiResult<Option<User>> {
        let Some(token) = token.filter(|value| !value.is_empty()) else {
            return Ok(None);
        };
        let conn = self.conn();
        let row = conn
            .query_row(
                "SELECT users.id, users.username, users.display_name, users.role, sessions.expires_at
                 FROM sessions JOIN users ON users.id = sessions.user_id
                 WHERE sessions.token = ?",
                params![token],
                |row| {
                    Ok((
                        User {
                            id: row.get(0)?,
                            username: row.get(1)?,
                            display_name: row.get(2)?,
                            role: row.get(3)?,
                            created_at: None,
                        },
                        row.get::<_, String>(4)?,
                    ))
                },
            )
            .optional()?;
        let Some((user, expires_at)) = row else {
            return Ok(None);
        };
        drop(conn);
        if self.user_disabled(user.id)? {
            return Ok(None);
        }
        if expires_at < now() {
            self.conn()
                .execute("DELETE FROM sessions WHERE token = ?", params![token])?;
            return Ok(None);
        }
        Ok(Some(user))
    }

    pub fn delete_session(&self, token: Option<&str>) -> ApiResult<()> {
        if let Some(token) = token.filter(|value| !value.is_empty()) {
            self.conn()
                .execute("DELETE FROM sessions WHERE token = ?", params![token])?;
        }
        Ok(())
    }

    pub fn setting(&self, key: &str) -> ApiResult<String> {
        let conn = self.conn();
        let value = conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?",
                params![key],
                |row| row.get::<_, String>(0),
            )
            .optional()?;
        Ok(value.unwrap_or_default())
    }

    pub fn set_setting(&self, key: &str, value: &str) -> ApiResult<()> {
        self.conn().execute(
            "INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn all_settings(&self) -> ApiResult<Vec<(String, String)>> {
        let conn = self.conn();
        let mut stmt = conn.prepare("SELECT key, value FROM settings")?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn list_recipes(&self, query: &str, tag: &str) -> ApiResult<Vec<Value>> {
        self.list_recipes_filtered(query, tag, "")
    }

    pub fn list_recipes_filtered(
        &self,
        query: &str,
        tag: &str,
        category: &str,
    ) -> ApiResult<Vec<Value>> {
        let conn = self.conn();
        let mut sql = String::from("SELECT id FROM recipes");
        let mut clauses = Vec::new();
        let mut args: Vec<String> = Vec::new();
        if !query.is_empty() {
            clauses.push(
                "(title LIKE ? OR notes LIKE ? OR source_name LIKE ? OR id IN (SELECT recipe_id FROM ingredients WHERE text LIKE ? OR IFNULL(original,'') LIKE ? OR IFNULL(item,'') LIKE ?))",
            );
            let like = format!("%{query}%");
            args.extend([
                like.clone(),
                like.clone(),
                like.clone(),
                like.clone(),
                like.clone(),
                like,
            ]);
        }
        if !tag.is_empty() {
            clauses.push(
                "id IN (SELECT recipe_id FROM recipe_tags JOIN tags ON tags.id = recipe_tags.tag_id WHERE tags.name = ?)",
            );
            args.push(tag.to_string());
        }
        if !category.is_empty() {
            clauses.push(
                "id IN (SELECT recipe_id FROM recipe_categories JOIN categories ON categories.id = recipe_categories.category_id WHERE categories.name = ?)",
            );
            args.push(category.to_string());
        }
        if !clauses.is_empty() {
            sql.push_str(" WHERE ");
            sql.push_str(&clauses.join(" AND "));
        }
        sql.push_str(" ORDER BY updated_at DESC");
        let mut stmt = conn.prepare(&sql)?;
        let ids: Vec<i64> = stmt
            .query_map(rusqlite::params_from_iter(args.iter()), |row| row.get(0))?
            .filter_map(Result::ok)
            .collect();
        drop(stmt);
        drop(conn);
        let mut recipes = Vec::new();
        for id in ids {
            if let Some(recipe) = self.get_recipe(id)? {
                recipes.push(recipe);
            }
        }
        Ok(recipes)
    }

    pub fn get_recipe(&self, recipe_id: i64) -> ApiResult<Option<Value>> {
        self.recipe_payload(recipe_id, None)
    }

    pub fn get_recipe_scaled(&self, recipe_id: i64, servings: f64) -> ApiResult<Option<Value>> {
        self.recipe_payload(recipe_id, Some(servings))
    }

    fn recipe_payload(&self, recipe_id: i64, scale_to: Option<f64>) -> ApiResult<Option<Value>> {
        let conn = self.conn();
        let row = conn
            .query_row(
                "SELECT id, title, servings, servings_count, servings_label, prep_time, cook_time, total_time,
                        notes, source_url, source_name, raw_import, photo_name, created_by, created_at, updated_at
                 FROM recipes WHERE id = ?",
                params![recipe_id],
                |row| {
                    Ok(RecipeRow {
                        id: row.get(0)?,
                        title: row.get(1)?,
                        servings: row.get(2)?,
                        servings_count: row.get(3)?,
                        servings_label: row.get::<_, Option<String>>(4)?.unwrap_or_default(),
                        prep_time: row.get(5)?,
                        cook_time: row.get(6)?,
                        total_time: row.get(7)?,
                        notes: row.get(8)?,
                        source_url: row.get(9)?,
                        source_name: row.get(10)?,
                        raw_import: row.get(11)?,
                        photo_name: row.get(12)?,
                        created_by: row.get(13)?,
                        created_at: row.get(14)?,
                        updated_at: row.get(15)?,
                    })
                },
            )
            .optional()?;
        let Some(row) = row else {
            return Ok(None);
        };
        let mut ingredients = load_ingredients(&conn, recipe_id)?;
        let steps = load_steps(&conn, recipe_id)?;
        let tags = load_tags(&conn, recipe_id)?;
        let cooked: Option<String> = conn
            .query_row(
                "SELECT cooked_on FROM cooks WHERE recipe_id = ? ORDER BY cooked_on DESC, id DESC LIMIT 1",
                params![recipe_id],
                |row| row.get(0),
            )
            .optional()?;
        drop(conn);

        let mut servings = row.servings.clone();
        let mut servings_count = row
            .servings_count
            .or_else(|| parse_servings_count(&row.servings));
        let mut label = if row.servings_label.trim().is_empty() {
            servings_label(&row.servings, servings_count)
        } else {
            row.servings_label.clone()
        };
        if let Some(target) = scale_to {
            if let Some(current) = servings_count.filter(|value| *value > 0.0) {
                let factor = target / current;
                for ingredient in &mut ingredients {
                    if !ingredient.amount.trim().is_empty() {
                        ingredient.amount = scale_amount(&ingredient.amount, factor);
                    }
                }
            }
            servings_count = Some(target);
            if label.trim().is_empty() {
                label = "servings".into();
            }
            servings = format_servings(target, &label);
        }

        let ingredient_lines: Vec<String> =
            ingredients.iter().map(Ingredient::display_line).collect();
        let step_lines: Vec<String> = steps.iter().map(|step| step.text.clone()).collect();
        let last_cooked = cooked.unwrap_or_default();
        let photo_url = if row.photo_name.is_empty() {
            String::new()
        } else {
            format!("/api/photos/{}", row.photo_name)
        };
        Ok(Some(json!({
            "id": row.id,
            "title": row.title,
            "servings": servings,
            "servings_count": servings_count,
            "servings_label": label,
            "prep_time": row.prep_time,
            "cook_time": row.cook_time,
            "total_time": row.total_time,
            "notes": row.notes,
            "source_url": row.source_url,
            "source_name": row.source_name,
            "raw_import": row.raw_import,
            "photo_name": row.photo_name,
            "photo_url": photo_url,
            "created_by": row.created_by,
            "created_at": row.created_at,
            "updated_at": row.updated_at,
            "ingredients": ingredients,
            "steps": steps,
            "ingredient_lines": ingredient_lines,
            "step_lines": step_lines,
            "tags": tags,
            "categories": self.recipe_categories(recipe_id)?,
            "meal_plan": self.recipe_counts_as_meal(recipe_id)?,
            "last_cooked": last_cooked,
            "days_since_cooked": days_since(&last_cooked),
        })))
    }

    pub fn save_recipe(
        &self,
        data: &Value,
        user_id: i64,
        recipe_id: Option<i64>,
    ) -> ApiResult<Value> {
        let title = data
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        if title.is_empty() {
            return Err(ApiError::bad_request(
                "Give the recipe a title before saving.",
            ));
        }
        let ingredients = parse_ingredients_value(data.get("ingredients"));
        let steps = parse_steps_value(data.get("steps"));
        let tags = parse_tags_value(data.get("tags"));
        let photo_name = data
            .get("photo_name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        if !photo_name.is_empty()
            && (photo_name.contains('/')
                || photo_name.contains('\\')
                || photo_name.starts_with('.'))
        {
            return Err(ApiError::bad_request("That photo name is not allowed."));
        }
        let servings = string_field(data, "servings");
        let servings_count = data
            .get("servings_count")
            .and_then(Value::as_f64)
            .or_else(|| parse_servings_count(&servings));
        let servings_label_value = {
            let given = string_field(data, "servings_label");
            if given.is_empty() {
                servings_label(&servings, servings_count)
            } else {
                given
            }
        };
        let fields = RecipeWrite {
            title,
            servings,
            servings_count,
            servings_label: servings_label_value,
            prep_time: string_field(data, "prep_time"),
            cook_time: string_field(data, "cook_time"),
            total_time: string_field(data, "total_time"),
            notes: string_field(data, "notes"),
            source_url: string_field(data, "source_url"),
            source_name: string_field(data, "source_name"),
            raw_import: data
                .get("raw_import")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            photo_name,
        };
        let stamp = now();
        let conn = self.conn();
        let recipe_id = if let Some(recipe_id) = recipe_id {
            let exists: Option<i64> = conn
                .query_row(
                    "SELECT id FROM recipes WHERE id = ?",
                    params![recipe_id],
                    |row| row.get(0),
                )
                .optional()?;
            if exists.is_none() {
                return Err(ApiError::not_found("That recipe is not in the book."));
            }
            conn.execute(
                "UPDATE recipes SET title=?, servings=?, servings_count=?, servings_label=?, prep_time=?, cook_time=?, total_time=?,
                 notes=?, source_url=?, source_name=?, raw_import=?, photo_name=?, updated_at=? WHERE id=?",
                params![
                    fields.title,
                    fields.servings,
                    fields.servings_count,
                    fields.servings_label,
                    fields.prep_time,
                    fields.cook_time,
                    fields.total_time,
                    fields.notes,
                    fields.source_url,
                    fields.source_name,
                    fields.raw_import,
                    fields.photo_name,
                    stamp,
                    recipe_id
                ],
            )?;
            conn.execute(
                "DELETE FROM ingredients WHERE recipe_id = ?",
                params![recipe_id],
            )?;
            conn.execute("DELETE FROM steps WHERE recipe_id = ?", params![recipe_id])?;
            recipe_id
        } else {
            conn.execute(
                "INSERT INTO recipes (
                    title, servings, servings_count, servings_label, prep_time, cook_time, total_time, notes,
                    source_url, source_name, raw_import, photo_name, created_by, created_at, updated_at
                 ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                params![
                    fields.title,
                    fields.servings,
                    fields.servings_count,
                    fields.servings_label,
                    fields.prep_time,
                    fields.cook_time,
                    fields.total_time,
                    fields.notes,
                    fields.source_url,
                    fields.source_name,
                    fields.raw_import,
                    fields.photo_name,
                    user_id,
                    stamp,
                    stamp
                ],
            )?;
            conn.last_insert_rowid()
        };
        for (index, ingredient) in ingredients.iter().enumerate() {
            let text = ingredient_text(ingredient);
            conn.execute(
                "INSERT INTO ingredients (recipe_id, position, text, amount, unit, item, prep, optional, original)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
                params![
                    recipe_id,
                    index as i64,
                    text,
                    ingredient.amount,
                    ingredient.unit,
                    ingredient.item,
                    ingredient.prep,
                    if ingredient.optional { 1 } else { 0 },
                    ingredient.original
                ],
            )?;
        }
        for (index, step) in steps.iter().enumerate() {
            conn.execute(
                "INSERT INTO steps (recipe_id, position, text, timer_minutes) VALUES (?, ?, ?, ?)",
                params![recipe_id, index as i64, step.text, step.timer_minutes],
            )?;
        }
        set_tags(&conn, recipe_id, &tags)?;
        drop(conn);
        self.get_recipe(recipe_id)?
            .ok_or_else(|| ApiError::internal("The recipe could not be loaded after saving."))
    }

    pub fn delete_recipe(&self, recipe_id: i64) -> ApiResult<()> {
        let conn = self.conn();
        let photo: Option<String> = conn
            .query_row(
                "SELECT photo_name FROM recipes WHERE id = ?",
                params![recipe_id],
                |row| row.get(0),
            )
            .optional()?;
        let Some(photo) = photo else {
            return Err(ApiError::not_found("That recipe is not in the book."));
        };
        conn.execute("DELETE FROM recipes WHERE id = ?", params![recipe_id])?;
        if !photo.is_empty() {
            let still_used: Option<i64> = conn
                .query_row(
                    "SELECT 1 FROM recipes WHERE photo_name = ? LIMIT 1",
                    params![photo],
                    |row| row.get(0),
                )
                .optional()?;
            if still_used.is_none() {
                let path = self.config.photo_dir.join(&photo);
                if path.exists() {
                    let _ = std::fs::remove_file(path);
                }
            }
        }
        Ok(())
    }

    pub fn list_tags(&self) -> ApiResult<Vec<String>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT tags.name FROM tags
             JOIN recipe_tags ON recipe_tags.tag_id = tags.id
             GROUP BY tags.id
             ORDER BY tags.name",
        )?;
        let rows = stmt.query_map([], |row| row.get(0))?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn photo_path(&self, name: &str) -> ApiResult<PathBuf> {
        if name.is_empty() || name.contains('/') || name.contains('\\') || name.starts_with('.') {
            return Err(ApiError::bad_request("Bad photo."));
        }
        Ok(self.config.photo_dir.join(name))
    }

    pub fn create_import(&self, user_id: i64, kind: &str) -> ApiResult<String> {
        let id = import_id();
        let stamp = now();
        self.conn().execute(
            "INSERT INTO imports (id, user_id, kind, status, progress, created_at, updated_at)
             VALUES (?, ?, ?, 'queued', 'Waiting to start', ?, ?)",
            params![id, user_id, kind, stamp, stamp],
        )?;
        Ok(id)
    }

    pub fn update_import(
        &self,
        import_id: &str,
        status: Option<&str>,
        progress: Option<&str>,
        error: Option<&str>,
        draft_json: Option<&str>,
    ) -> ApiResult<()> {
        let conn = self.conn();
        let current = conn
            .query_row(
                "SELECT status, progress, error, draft_json FROM imports WHERE id = ?",
                params![import_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                    ))
                },
            )
            .optional()?;
        let Some((cur_status, cur_progress, cur_error, cur_draft)) = current else {
            return Ok(());
        };
        conn.execute(
            "UPDATE imports SET status=?, progress=?, error=?, draft_json=?, updated_at=? WHERE id=?",
            params![
                status.unwrap_or(&cur_status),
                progress.unwrap_or(&cur_progress),
                error.unwrap_or(&cur_error),
                draft_json.unwrap_or(&cur_draft),
                now(),
                import_id
            ],
        )?;
        Ok(())
    }

    pub fn get_import(&self, import_id: &str) -> ApiResult<Option<Value>> {
        let conn = self.conn();
        let row = conn
            .query_row(
                "SELECT imports.id, imports.user_id, imports.kind, imports.status, imports.progress, imports.error,
                        imports.draft_json, imports.created_at, users.display_name
                 FROM imports JOIN users ON users.id = imports.user_id
                 WHERE imports.id = ?",
                params![import_id],
                import_from_row,
            )
            .optional()?;
        Ok(row)
    }

    pub fn import_owner(&self, import_id: &str) -> ApiResult<Option<i64>> {
        let conn = self.conn();
        let user_id = conn
            .query_row(
                "SELECT user_id FROM imports WHERE id = ?",
                params![import_id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(user_id)
    }

    pub fn import_kind(&self, import_id: &str) -> ApiResult<Option<String>> {
        let conn = self.conn();
        let kind = conn
            .query_row(
                "SELECT kind FROM imports WHERE id = ?",
                params![import_id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(kind)
    }

    pub fn list_imports(&self) -> ApiResult<Vec<Value>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT imports.id, imports.user_id, imports.kind, imports.status, imports.progress, imports.error,
                    imports.draft_json, imports.created_at, users.display_name
             FROM imports JOIN users ON users.id = imports.user_id
             ORDER BY imports.created_at DESC
             LIMIT 40",
        )?;
        let rows = stmt.query_map([], import_from_row)?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    fn migrate_invites(&self) -> ApiResult<()> {
        let conn = self.conn();
        add_column(&conn, "invites", "kind", "TEXT NOT NULL DEFAULT 'join'")?;
        add_column(&conn, "invites", "display_name", "TEXT NOT NULL DEFAULT ''")?;
        add_column(&conn, "invites", "username", "TEXT NOT NULL DEFAULT ''")?;
        add_column(&conn, "invites", "user_id", "INTEGER REFERENCES users(id)")?;
        Ok(())
    }

    pub fn create_invite(&self, user_id: i64) -> ApiResult<String> {
        self.create_join_invite(user_id, 0, "", "")
    }

    pub fn create_join_invite(
        &self,
        created_by: i64,
        org_id: i64,
        display_name: &str,
        username: &str,
    ) -> ApiResult<String> {
        let display_name = display_name.trim();
        let username = username.trim().to_lowercase();
        if display_name.is_empty() || username.is_empty() {
            return Err(ApiError::bad_request(
                "A name and username are required for the invite.",
            ));
        }
        if self.get_user_by_username(&username)?.is_some() {
            return Err(ApiError::bad_request("That username is already taken."));
        }
        self.insert_invite(
            created_by,
            org_id,
            "join",
            display_name,
            &username,
            None,
        )
    }

    pub fn create_signin_invite(
        &self,
        created_by: i64,
        org_id: i64,
        user_id: i64,
    ) -> ApiResult<String> {
        let user = self
            .get_user(user_id)?
            .ok_or_else(|| ApiError::not_found("That person is not in the book."))?;
        if self.user_disabled(user_id)? {
            return Err(ApiError::bad_request("That account is turned off."));
        }
        self.insert_invite(
            created_by,
            org_id,
            "signin",
            &user.display_name,
            &user.username,
            Some(user_id),
        )
    }

    fn insert_invite(
        &self,
        created_by: i64,
        org_id: i64,
        kind: &str,
        display_name: &str,
        username: &str,
        user_id: Option<i64>,
    ) -> ApiResult<String> {
        let token = invite_token();
        let created = Utc::now();
        let expires = created + Duration::days(14);
        self.conn().execute(
            "INSERT INTO invites (token, created_by, created_at, expires_at, org_id, kind, display_name, username, user_id)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            params![
                token,
                created_by,
                stamp(created),
                stamp(expires),
                if org_id == 0 { None } else { Some(org_id) },
                kind,
                display_name,
                username,
                user_id
            ],
        )?;
        Ok(token)
    }

    pub fn get_invite(&self, token: &str) -> ApiResult<Option<(bool,)>> {
        Ok(self.invite_record(token)?.map(|invite| (invite.spent,)))
    }

    pub fn invite_record(&self, token: &str) -> ApiResult<Option<InviteRecord>> {
        let conn = self.conn();
        let row = conn
            .query_row(
                "SELECT expires_at, used_by, IFNULL(kind, 'join'), IFNULL(display_name, ''),
                        IFNULL(username, ''), user_id, org_id
                 FROM invites WHERE token = ?",
                params![token],
                |row| {
                    Ok(InviteRecord {
                        spent: false,
                        expires_at: row.get(0)?,
                        used_by: row.get(1)?,
                        kind: row.get(2)?,
                        display_name: row.get(3)?,
                        username: row.get(4)?,
                        user_id: row.get(5)?,
                        org_id: row.get(6)?,
                    })
                },
            )
            .optional()?;
        Ok(row.map(|mut invite| {
            invite.spent = invite.expires_at < now()
                || invite.used_by.is_some()
                || invite.username.trim().is_empty();
            invite
        }))
    }

    pub fn use_invite(&self, token: &str, user_id: i64) -> ApiResult<()> {
        let changed = self.conn().execute(
            "UPDATE invites SET used_by = ? WHERE token = ? AND used_by IS NULL AND expires_at >= ?",
            params![user_id, token, now()],
        )?;
        if changed == 0 {
            return Err(ApiError::not_found("That invite is no longer good."));
        }
        Ok(())
    }

    pub fn log_cook(&self, recipe_id: i64, user_id: i64, cooked_on: &str) -> ApiResult<()> {
        if self.get_recipe(recipe_id)?.is_none() {
            return Err(ApiError::not_found("That recipe is not in the book."));
        }
        self.conn().execute(
            "INSERT INTO cooks (recipe_id, user_id, cooked_on, created_at) VALUES (?, ?, ?, ?)",
            params![recipe_id, user_id, cooked_on, now()],
        )?;
        Ok(())
    }

    pub fn last_cooked_map(&self) -> ApiResult<std::collections::HashMap<i64, String>> {
        let conn = self.conn();
        let mut stmt =
            conn.prepare("SELECT recipe_id, MAX(cooked_on) FROM cooks GROUP BY recipe_id")?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn meal_slots(
        &self,
        org_id: i64,
        week_start: &str,
    ) -> ApiResult<std::collections::HashMap<(i64, i64), Option<i64>>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT day, IFNULL(slot, 0), recipe_id FROM meal_slots WHERE org_id = ? AND week_start = ?",
        )?;
        let rows = stmt.query_map(params![org_id, week_start], |row| {
            Ok((
                (row.get::<_, i64>(0)?, row.get::<_, i64>(1)?),
                row.get::<_, Option<i64>>(2)?,
            ))
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn planned_recipe_ids(&self, org_id: i64, week_start: &str) -> ApiResult<Vec<i64>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT recipe_id FROM meal_slots WHERE org_id = ? AND week_start = ? AND recipe_id IS NOT NULL",
        )?;
        let rows = stmt.query_map(params![org_id, week_start], |row| row.get(0))?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn clear_slot(&self, org_id: i64, week_start: &str, day: i64, slot: i64) -> ApiResult<()> {
        self.conn().execute(
            "DELETE FROM meal_slots WHERE org_id = ? AND week_start = ? AND day = ? AND slot = ?",
            params![org_id, week_start, day, slot],
        )?;
        Ok(())
    }

    pub fn set_slot(
        &self,
        org_id: i64,
        week_start: &str,
        day: i64,
        slot: i64,
        recipe_id: i64,
    ) -> ApiResult<()> {
        self.conn().execute(
            "INSERT INTO meal_slots (org_id, week_start, day, slot, recipe_id) VALUES (?, ?, ?, ?, ?)
             ON CONFLICT(org_id, week_start, day, slot) DO UPDATE SET recipe_id = excluded.recipe_id",
            params![org_id, week_start, day, slot, recipe_id],
        )?;
        Ok(())
    }

    pub fn checkpoint(&self) -> ApiResult<()> {
        self.conn()
            .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
        Ok(())
    }
}

struct RecipeRow {
    id: i64,
    title: String,
    servings: String,
    servings_count: Option<f64>,
    servings_label: String,
    prep_time: String,
    cook_time: String,
    total_time: String,
    notes: String,
    source_url: String,
    source_name: String,
    raw_import: String,
    photo_name: String,
    created_by: Option<i64>,
    created_at: String,
    updated_at: String,
}

struct RecipeWrite {
    title: String,
    servings: String,
    servings_count: Option<f64>,
    servings_label: String,
    prep_time: String,
    cook_time: String,
    total_time: String,
    notes: String,
    source_url: String,
    source_name: String,
    raw_import: String,
    photo_name: String,
}

fn add_column(conn: &Connection, table: &str, column: &str, decl: &str) -> ApiResult<()> {
    if column_exists(conn, table, column)? {
        return Ok(());
    }
    conn.execute(
        &format!("ALTER TABLE {table} ADD COLUMN {column} {decl}"),
        [],
    )?;
    Ok(())
}

fn column_exists(conn: &Connection, table: &str, column: &str) -> ApiResult<bool> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let names = stmt.query_map([], |row| row.get::<_, String>(1))?;
    for name in names {
        if name? == column {
            return Ok(true);
        }
    }
    Ok(false)
}

fn migrate_structured(conn: &Connection) -> ApiResult<()> {
    {
        let mut stmt =
            conn.prepare("SELECT id, servings, servings_count, servings_label FROM recipes")?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<f64>>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        })?;
        let recipes: Vec<_> = rows.filter_map(Result::ok).collect();
        drop(stmt);
        for (id, servings, count, label) in recipes {
            let parsed_count = count.or_else(|| parse_servings_count(&servings));
            let parsed_label = match label {
                Some(value) if !value.trim().is_empty() => value,
                _ => servings_label(&servings, parsed_count),
            };
            conn.execute(
                "UPDATE recipes SET servings_count = ?, servings_label = ? WHERE id = ?",
                params![parsed_count, parsed_label, id],
            )?;
        }
    }
    {
        let mut stmt =
            conn.prepare("SELECT id, text, amount, unit, item, prep, original FROM ingredients")?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<String>>(5)?,
                row.get::<_, Option<String>>(6)?,
            ))
        })?;
        let ingredients: Vec<_> = rows.filter_map(Result::ok).collect();
        drop(stmt);
        for (id, text, amount, unit, item, prep, original) in ingredients {
            let already = original.as_deref().unwrap_or("").trim();
            let amount_filled = amount.as_deref().unwrap_or("").trim();
            let unit_filled = unit.as_deref().unwrap_or("").trim();
            let item_filled = item.as_deref().unwrap_or("").trim();
            let source = if !already.is_empty() {
                already.to_string()
            } else {
                text.clone()
            };
            let stubby = amount_filled.is_empty()
                && unit_filled.is_empty()
                && (item_filled.is_empty() || item_filled == source);
            if !stubby && !already.is_empty() {
                continue;
            }
            let parsed = parse_ingredient_line(&source);
            let original_value = if parsed.original.trim().is_empty() {
                source.clone()
            } else {
                parsed.original.clone()
            };
            conn.execute(
                "UPDATE ingredients SET amount=?, unit=?, item=?, prep=?, optional=?, original=? WHERE id=?",
                params![
                    parsed.amount,
                    parsed.unit,
                    parsed.item,
                    parsed.prep,
                    if parsed.optional { 1 } else { 0 },
                    original_value,
                    id
                ],
            )?;
            let _ = (unit, prep);
        }
    }
    {
        let mut stmt = conn.prepare("SELECT id, text, timer_minutes FROM steps")?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<f64>>(2)?,
            ))
        })?;
        let steps: Vec<_> = rows.filter_map(Result::ok).collect();
        drop(stmt);
        for (id, text, timer) in steps {
            if timer.is_some() {
                continue;
            }
            let parsed = parse_step_line(&text);
            if parsed.timer_minutes.is_some() {
                conn.execute(
                    "UPDATE steps SET timer_minutes = ? WHERE id = ?",
                    params![parsed.timer_minutes, id],
                )?;
            }
        }
    }
    Ok(())
}

fn load_ingredients(conn: &Connection, recipe_id: i64) -> ApiResult<Vec<Ingredient>> {
    let mut stmt = conn.prepare(
        "SELECT text, amount, unit, item, prep, optional, original
         FROM ingredients WHERE recipe_id = ? ORDER BY position",
    )?;
    let rows = stmt.query_map(params![recipe_id], |row| {
        let text: String = row.get(0)?;
        let amount: Option<String> = row.get(1)?;
        let unit: Option<String> = row.get(2)?;
        let item: Option<String> = row.get(3)?;
        let prep: Option<String> = row.get(4)?;
        let optional: i64 = row.get::<_, Option<i64>>(5)?.unwrap_or(0);
        let original: Option<String> = row.get(6)?;
        Ok((text, amount, unit, item, prep, optional, original))
    })?;
    let mut ingredients = Vec::new();
    for row in rows {
        let (text, amount, unit, item, prep, optional, original) = row?;
        let original = original
            .filter(|value| !value.trim().is_empty())
            .unwrap_or(text);
        let mut ingredient = Ingredient {
            amount: amount.unwrap_or_default(),
            unit: unit.unwrap_or_default(),
            item: item.unwrap_or_default(),
            prep: prep.unwrap_or_default(),
            optional: optional != 0,
            original: original.clone(),
        };
        if ingredient.amount.trim().is_empty()
            && ingredient.unit.trim().is_empty()
            && ingredient.item.trim().is_empty()
        {
            ingredient = parse_ingredient_line(&original);
            if ingredient.original.trim().is_empty() {
                ingredient.original = original;
            }
        }
        ingredients.push(ingredient);
    }
    Ok(ingredients)
}

fn load_steps(conn: &Connection, recipe_id: i64) -> ApiResult<Vec<Step>> {
    let mut stmt = conn
        .prepare("SELECT text, timer_minutes FROM steps WHERE recipe_id = ? ORDER BY position")?;
    let rows = stmt.query_map(params![recipe_id], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, Option<f64>>(1)?))
    })?;
    let mut steps = Vec::new();
    for row in rows {
        let (text, timer) = row?;
        let mut step = parse_step_line(&text);
        if step.text.trim().is_empty() {
            step.text = text;
        }
        if timer.is_some() {
            step.timer_minutes = timer;
        }
        steps.push(step);
    }
    Ok(steps)
}

fn load_tags(conn: &Connection, recipe_id: i64) -> ApiResult<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT tags.name FROM tags
         JOIN recipe_tags ON recipe_tags.tag_id = tags.id
         WHERE recipe_tags.recipe_id = ?
         ORDER BY tags.name",
    )?;
    let rows = stmt.query_map(params![recipe_id], |row| row.get(0))?;
    Ok(rows.filter_map(Result::ok).collect())
}

fn set_tags(conn: &Connection, recipe_id: i64, tags: &[String]) -> ApiResult<()> {
    conn.execute(
        "DELETE FROM recipe_tags WHERE recipe_id = ?",
        params![recipe_id],
    )?;
    for raw in tags {
        let name = raw.trim().to_lowercase();
        if name.is_empty() {
            continue;
        }
        conn.execute(
            "INSERT OR IGNORE INTO tags (name) VALUES (?)",
            params![name],
        )?;
        let tag_id: i64 =
            conn.query_row("SELECT id FROM tags WHERE name = ?", params![name], |row| {
                row.get(0)
            })?;
        conn.execute(
            "INSERT OR IGNORE INTO recipe_tags (recipe_id, tag_id) VALUES (?, ?)",
            params![recipe_id, tag_id],
        )?;
    }
    Ok(())
}

fn import_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Value> {
    let draft_json: String = row.get(6)?;
    let mut draft = if draft_json.trim().is_empty() {
        Value::Null
    } else {
        serde_json::from_str(&draft_json).unwrap_or(Value::Null)
    };
    let photo_name = draft
        .get("photo_name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if !photo_name.is_empty() {
        if let Some(obj) = draft.as_object_mut() {
            obj.insert(
                "photo_url".into(),
                Value::String(format!("/api/photos/{photo_name}")),
            );
        }
    }
    Ok(json!({
        "id": row.get::<_, String>(0)?,
        "user_id": row.get::<_, i64>(1)?,
        "kind": row.get::<_, String>(2)?,
        "status": row.get::<_, String>(3)?,
        "progress": row.get::<_, String>(4)?,
        "error": row.get::<_, String>(5)?,
        "draft": draft,
        "created_at": row.get::<_, String>(7)?,
        "display_name": row.get::<_, String>(8)?,
    }))
}

pub fn public_import(job: &Value) -> Value {
    json!({
        "id": job.get("id").cloned().unwrap_or(Value::Null),
        "kind": job.get("kind").cloned().unwrap_or(Value::Null),
        "status": job.get("status").cloned().unwrap_or(Value::Null),
        "progress": job.get("progress").cloned().unwrap_or(Value::Null),
        "error": job.get("error").cloned().unwrap_or(Value::Null),
        "draft": job.get("draft").cloned().unwrap_or(Value::Null),
        "created_at": job.get("created_at").cloned().unwrap_or(Value::Null),
        "display_name": job.get("display_name").cloned().unwrap_or(Value::String(String::new())),
    })
}

pub(crate) fn now() -> String {
    stamp(Utc::now())
}

fn stamp(value: chrono::DateTime<Utc>) -> String {
    value.to_rfc3339_opts(SecondsFormat::Secs, false)
}

fn days_since(cooked_on: &str) -> Option<i64> {
    if cooked_on.is_empty() {
        return None;
    }
    let then = chrono::NaiveDate::parse_from_str(cooked_on, "%Y-%m-%d").ok()?;
    Some((Local::now().date_naive() - then).num_days())
}

fn string_field(data: &Value, key: &str) -> String {
    match data.get(key) {
        Some(Value::String(text)) => text.trim().to_string(),
        Some(Value::Number(number)) => number.to_string(),
        Some(other) if !other.is_null() => other.to_string().trim_matches('"').to_string(),
        _ => String::new(),
    }
}

fn ingredient_text(ingredient: &Ingredient) -> String {
    if !ingredient.original.trim().is_empty() {
        ingredient.original.trim().to_string()
    } else {
        ingredient.display_line()
    }
}

fn format_servings(count: f64, label: &str) -> String {
    let number = if (count - count.round()).abs() < f64::EPSILON {
        format!("{}", count.round() as i64)
    } else {
        format!("{count}")
    };
    if label.trim().is_empty() {
        number
    } else {
        format!("{number} {}", label.trim())
    }
}

pub(crate) fn today() -> String {
    Local::now().date_naive().format("%Y-%m-%d").to_string()
}
