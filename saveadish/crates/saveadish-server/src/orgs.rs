use crate::auth::hash_password;
use crate::db::{now, Db, User};
use crate::error::{ApiError, ApiResult};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};

pub fn migrate(db: &Db) -> ApiResult<()> {
    let conn = db.conn();
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS orgs (
          id INTEGER PRIMARY KEY,
          name TEXT NOT NULL,
          created_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS org_members (
          org_id INTEGER NOT NULL REFERENCES orgs(id) ON DELETE CASCADE,
          user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
          role TEXT NOT NULL DEFAULT 'member',
          PRIMARY KEY (org_id, user_id)
        );
        CREATE TABLE IF NOT EXISTS recipe_shares (
          recipe_id INTEGER NOT NULL REFERENCES recipes(id) ON DELETE CASCADE,
          org_id INTEGER NOT NULL REFERENCES orgs(id) ON DELETE CASCADE,
          PRIMARY KEY (recipe_id, org_id)
        );
        "#,
    )?;
    add_column(&conn, "users", "disabled", "INTEGER NOT NULL DEFAULT 0")?;
    add_column(&conn, "recipes", "org_id", "INTEGER REFERENCES orgs(id)")?;
    add_column(
        &conn,
        "recipes",
        "visibility",
        "TEXT NOT NULL DEFAULT 'org'",
    )?;
    add_column(&conn, "invites", "org_id", "INTEGER REFERENCES orgs(id)")?;
    add_column(&conn, "orgs", "meals_per_day", "INTEGER NOT NULL DEFAULT 1")?;
    if !column_exists(&conn, "meal_slots", "org_id")? {
        conn.execute_batch(
            r#"
            CREATE TABLE meal_slots_org (
              org_id INTEGER NOT NULL,
              week_start TEXT NOT NULL,
              day INTEGER NOT NULL,
              recipe_id INTEGER REFERENCES recipes(id) ON DELETE SET NULL,
              PRIMARY KEY (org_id, week_start, day)
            );
            "#,
        )?;
        let org_id = ensure_default_org(&conn)?;
        conn.execute(
            "INSERT INTO meal_slots_org (org_id, week_start, day, recipe_id)
             SELECT ?, week_start, day, recipe_id FROM meal_slots",
            params![org_id],
        )?;
        conn.execute_batch(
            "DROP TABLE meal_slots;
             ALTER TABLE meal_slots_org RENAME TO meal_slots;",
        )?;
    }
    if !column_exists(&conn, "meal_slots", "slot")? {
        conn.execute_batch(
            r#"
            CREATE TABLE meal_slots_multi (
              org_id INTEGER NOT NULL,
              week_start TEXT NOT NULL,
              day INTEGER NOT NULL,
              slot INTEGER NOT NULL DEFAULT 0,
              recipe_id INTEGER REFERENCES recipes(id) ON DELETE SET NULL,
              PRIMARY KEY (org_id, week_start, day, slot)
            );
            INSERT INTO meal_slots_multi (org_id, week_start, day, slot, recipe_id)
            SELECT org_id, week_start, day, 0, recipe_id FROM meal_slots;
            DROP TABLE meal_slots;
            ALTER TABLE meal_slots_multi RENAME TO meal_slots;
            "#,
        )?;
    }
    let org_id = ensure_default_org(&conn)?;
    conn.execute(
        "UPDATE recipes SET org_id = ? WHERE org_id IS NULL",
        params![org_id],
    )?;
    conn.execute(
        "UPDATE recipes SET visibility = 'org' WHERE visibility IS NULL OR visibility = ''",
        [],
    )?;
    let mut users = conn.prepare("SELECT id, role FROM users")?;
    let rows = users.query_map([], |row| {
        Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
    })?;
    let people: Vec<(i64, String)> = rows.filter_map(Result::ok).collect();
    drop(users);
    for (user_id, role) in people {
        let org_role = if role == "admin" { "admin" } else { "member" };
        conn.execute(
            "INSERT OR IGNORE INTO org_members (org_id, user_id, role) VALUES (?, ?, ?)",
            params![org_id, user_id, org_role],
        )?;
    }
    conn.execute(
        "UPDATE invites SET org_id = ? WHERE org_id IS NULL",
        params![org_id],
    )?;
    Ok(())
}

fn ensure_default_org(conn: &rusqlite::Connection) -> ApiResult<i64> {
    let existing: Option<i64> = conn
        .query_row("SELECT id FROM orgs ORDER BY id LIMIT 1", [], |row| {
            row.get(0)
        })
        .optional()?;
    if let Some(id) = existing {
        return Ok(id);
    }
    conn.execute(
        "INSERT INTO orgs (name, created_at) VALUES (?, ?)",
        params!["Bradd family", now()],
    )?;
    Ok(conn.last_insert_rowid())
}

impl Db {
    pub fn user_disabled(&self, user_id: i64) -> ApiResult<bool> {
        let conn = self.conn();
        let disabled: i64 = conn
            .query_row(
                "SELECT IFNULL(disabled, 0) FROM users WHERE id = ?",
                params![user_id],
                |row| row.get(0),
            )
            .optional()?
            .unwrap_or(0);
        Ok(disabled != 0)
    }

    pub fn list_orgs_for(&self, user: &User) -> ApiResult<Vec<Value>> {
        let conn = self.conn();
        let sql = if user.role == "admin" {
            "SELECT orgs.id, orgs.name, IFNULL(org_members.role, 'admin'), IFNULL(orgs.meals_per_day, 1)
             FROM orgs
             LEFT JOIN org_members ON org_members.org_id = orgs.id AND org_members.user_id = ?
             ORDER BY orgs.name"
        } else {
            "SELECT orgs.id, orgs.name, org_members.role, IFNULL(orgs.meals_per_day, 1)
             FROM orgs
             JOIN org_members ON org_members.org_id = orgs.id
             WHERE org_members.user_id = ?
             ORDER BY orgs.name"
        };
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map(params![user.id], |row| {
            Ok(json!({
                "id": row.get::<_, i64>(0)?,
                "name": row.get::<_, String>(1)?,
                "role": row.get::<_, String>(2)?,
                "meals_per_day": row.get::<_, i64>(3)?,
            }))
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn create_org(&self, name: &str) -> ApiResult<Value> {
        let name = name.trim();
        if name.is_empty() {
            return Err(ApiError::bad_request("Give the family unit a name."));
        }
        let conn = self.conn();
        conn.execute(
            "INSERT INTO orgs (name, created_at) VALUES (?, ?)",
            params![name, now()],
        )?;
        let id = conn.last_insert_rowid();
        drop(conn);
        self.seed_categories(id)?;
        Ok(json!({"id": id, "name": name, "role": "admin"}))
    }

    pub fn meals_per_day(&self, org_id: i64) -> ApiResult<i64> {
        let conn = self.conn();
        let count: i64 = conn
            .query_row(
                "SELECT IFNULL(meals_per_day, 1) FROM orgs WHERE id = ?",
                params![org_id],
                |row| row.get(0),
            )
            .optional()?
            .unwrap_or(1);
        Ok(count.clamp(1, 4))
    }

    pub fn set_meals_per_day(&self, org_id: i64, count: i64) -> ApiResult<()> {
        if !(1..=4).contains(&count) {
            return Err(ApiError::bad_request("Choose 1 to 4 meals a day."));
        }
        let changed = self.conn().execute(
            "UPDATE orgs SET meals_per_day = ? WHERE id = ?",
            params![count, org_id],
        )?;
        if changed == 0 {
            return Err(ApiError::not_found(
                "That family unit is not on this server.",
            ));
        }
        Ok(())
    }

    pub fn rename_org(&self, org_id: i64, name: &str) -> ApiResult<()> {
        let name = name.trim();
        if name.is_empty() {
            return Err(ApiError::bad_request("Give the family unit a name."));
        }
        let changed = self.conn().execute(
            "UPDATE orgs SET name = ? WHERE id = ?",
            params![name, org_id],
        )?;
        if changed == 0 {
            return Err(ApiError::not_found(
                "That family unit is not on this server.",
            ));
        }
        Ok(())
    }

    pub fn org_ids_for(&self, user_id: i64) -> ApiResult<Vec<i64>> {
        let conn = self.conn();
        let mut stmt = conn.prepare("SELECT org_id FROM org_members WHERE user_id = ?")?;
        let rows = stmt.query_map(params![user_id], |row| row.get(0))?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn default_org_id(&self, user: &User) -> ApiResult<i64> {
        if let Some(id) = self
            .list_orgs_for(user)?
            .into_iter()
            .find_map(|org| org.get("id").and_then(Value::as_i64))
        {
            return Ok(id);
        }
        if user.role == "admin" {
            let conn = self.conn();
            let id: Option<i64> = conn
                .query_row("SELECT id FROM orgs ORDER BY id LIMIT 1", [], |row| {
                    row.get(0)
                })
                .optional()?;
            if let Some(id) = id {
                return Ok(id);
            }
        }
        Err(ApiError::bad_request(
            "This account is not in a family unit yet.",
        ))
    }

    pub fn can_manage_org(&self, user: &User, org_id: i64) -> ApiResult<bool> {
        if user.role == "admin" {
            return Ok(true);
        }
        let conn = self.conn();
        let role: Option<String> = conn
            .query_row(
                "SELECT role FROM org_members WHERE org_id = ? AND user_id = ?",
                params![org_id, user.id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(role.as_deref() == Some("admin"))
    }

    pub fn set_member(&self, org_id: i64, user_id: i64, role: &str) -> ApiResult<()> {
        let role = if role == "admin" { "admin" } else { "member" };
        if self.get_user(user_id)?.is_none() {
            return Err(ApiError::not_found("That person is not on this server."));
        }
        let exists: Option<i64> = self
            .conn()
            .query_row("SELECT id FROM orgs WHERE id = ?", params![org_id], |row| {
                row.get(0)
            })
            .optional()?;
        if exists.is_none() {
            return Err(ApiError::not_found(
                "That family unit is not on this server.",
            ));
        }
        self.conn().execute(
            "INSERT INTO org_members (org_id, user_id, role) VALUES (?, ?, ?)
             ON CONFLICT(org_id, user_id) DO UPDATE SET role = excluded.role",
            params![org_id, user_id, role],
        )?;
        Ok(())
    }

    pub fn remove_member(&self, org_id: i64, user_id: i64) -> ApiResult<()> {
        self.conn().execute(
            "DELETE FROM org_members WHERE org_id = ? AND user_id = ?",
            params![org_id, user_id],
        )?;
        Ok(())
    }

    pub fn list_people(&self, viewer: &User) -> ApiResult<Vec<Value>> {
        let users = self.list_users()?;
        let viewer_orgs = self.org_ids_for(viewer.id)?;
        let mut people = Vec::new();
        for user in users {
            let orgs = self.list_orgs_for(&user)?;
            if viewer.role != "admin" {
                let viewer_orgs = viewer_orgs.clone();
                let shared = orgs.iter().any(|org| {
                    org.get("id")
                        .and_then(Value::as_i64)
                        .map(|id| viewer_orgs.contains(&id))
                        .unwrap_or(false)
                });
                if !shared {
                    continue;
                }
            }
            people.push(json!({
                "id": user.id,
                "username": user.username,
                "display_name": user.display_name,
                "role": user.role,
                "disabled": self.user_disabled(user.id)?,
                "orgs": orgs,
            }));
        }
        Ok(people)
    }

    pub fn update_person(
        &self,
        user_id: i64,
        display_name: Option<&str>,
        role: Option<&str>,
        password: Option<&str>,
        disabled: Option<bool>,
    ) -> ApiResult<User> {
        let Some(current) = self.get_user(user_id)? else {
            return Err(ApiError::not_found("That person is not on this server."));
        };
        let conn = self.conn();
        if let Some(name) = display_name
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            conn.execute(
                "UPDATE users SET display_name = ? WHERE id = ?",
                params![name, user_id],
            )?;
        }
        if let Some(role) = role {
            let role = if role == "admin" { "admin" } else { "member" };
            conn.execute(
                "UPDATE users SET role = ? WHERE id = ?",
                params![role, user_id],
            )?;
        }
        if let Some(password) = password.filter(|value| !value.is_empty()) {
            if password.len() < 8 {
                return Err(ApiError::bad_request(
                    "Use a password of at least 8 characters.",
                ));
            }
            conn.execute(
                "UPDATE users SET password_hash = ? WHERE id = ?",
                params![hash_password(password), user_id],
            )?;
        }
        if let Some(disabled) = disabled {
            conn.execute(
                "UPDATE users SET disabled = ? WHERE id = ?",
                params![if disabled { 1 } else { 0 }, user_id],
            )?;
        }
        drop(conn);
        self.get_user(user_id)?
            .ok_or_else(|| ApiError::internal("That account could not be loaded."))
            .map(|mut user| {
                if user.display_name.is_empty() {
                    user.display_name = current.display_name;
                }
                user
            })
    }

    pub fn recipe_access(&self, user: &User, recipe_id: i64) -> ApiResult<(bool, bool)> {
        let conn = self.conn();
        let row: Option<(Option<i64>, String)> = conn
            .query_row(
                "SELECT org_id, IFNULL(visibility, 'org') FROM recipes WHERE id = ?",
                params![recipe_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let Some((org_id, visibility)) = row else {
            return Ok((false, false));
        };
        let shared_ids = if visibility == "shared" {
            let mut stmt = conn.prepare("SELECT org_id FROM recipe_shares WHERE recipe_id = ?")?;
            let ids = stmt
                .query_map(params![recipe_id], |row| row.get::<_, i64>(0))?
                .filter_map(Result::ok)
                .collect::<Vec<_>>();
            ids
        } else {
            Vec::new()
        };
        drop(conn);
        if user.role == "admin" {
            return Ok((true, true));
        }
        let orgs = self.org_ids_for(user.id)?;
        let owns = org_id.map(|id| orgs.contains(&id)).unwrap_or(false);
        if owns {
            return Ok((true, true));
        }
        if visibility == "community" {
            return Ok((true, false));
        }
        if visibility == "shared" {
            return Ok((shared_ids.iter().any(|id| orgs.contains(id)), false));
        }
        Ok((false, false))
    }

    pub fn visible_recipe_ids(&self, user: &User) -> ApiResult<Option<Vec<i64>>> {
        if user.role == "admin" {
            return Ok(None);
        }
        let conn = self.conn();
        let mut stmt = conn.prepare("SELECT id FROM recipes")?;
        let ids = stmt
            .query_map([], |row| row.get::<_, i64>(0))?
            .filter_map(Result::ok)
            .collect::<Vec<_>>();
        drop(stmt);
        drop(conn);
        let mut visible = Vec::new();
        for id in ids {
            if self.recipe_access(user, id)?.0 {
                visible.push(id);
            }
        }
        Ok(Some(visible))
    }

    pub fn recipe_share_payload(&self, recipe_id: i64) -> ApiResult<Value> {
        let conn = self.conn();
        let row: Option<(Option<i64>, String)> = conn
            .query_row(
                "SELECT org_id, IFNULL(visibility, 'org') FROM recipes WHERE id = ?",
                params![recipe_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let Some((org_id, visibility)) = row else {
            return Ok(json!({}));
        };
        let org_name = if let Some(org_id) = org_id {
            conn.query_row(
                "SELECT name FROM orgs WHERE id = ?",
                params![org_id],
                |row| row.get::<_, String>(0),
            )
            .optional()?
            .unwrap_or_default()
        } else {
            String::new()
        };
        let mut stmt = conn.prepare("SELECT org_id FROM recipe_shares WHERE recipe_id = ?")?;
        let shared = stmt
            .query_map(params![recipe_id], |row| row.get::<_, i64>(0))?
            .filter_map(Result::ok)
            .collect::<Vec<_>>();
        Ok(json!({
            "org_id": org_id,
            "org_name": org_name,
            "visibility": visibility,
            "shared_org_ids": shared,
        }))
    }

    pub fn set_recipe_share(
        &self,
        recipe_id: i64,
        org_id: Option<i64>,
        visibility: &str,
        shared_org_ids: &[i64],
    ) -> ApiResult<()> {
        let visibility = match visibility {
            "community" => "community",
            "shared" => "shared",
            _ => "org",
        };
        let conn = self.conn();
        if let Some(org_id) = org_id {
            conn.execute(
                "UPDATE recipes SET org_id = ?, visibility = ? WHERE id = ?",
                params![org_id, visibility, recipe_id],
            )?;
        } else {
            conn.execute(
                "UPDATE recipes SET visibility = ? WHERE id = ?",
                params![visibility, recipe_id],
            )?;
        }
        conn.execute(
            "DELETE FROM recipe_shares WHERE recipe_id = ?",
            params![recipe_id],
        )?;
        if visibility == "shared" {
            for share_id in shared_org_ids {
                conn.execute(
                    "INSERT OR IGNORE INTO recipe_shares (recipe_id, org_id) VALUES (?, ?)",
                    params![recipe_id, share_id],
                )?;
            }
        }
        Ok(())
    }

    pub fn assign_new_recipe(&self, recipe_id: i64, org_id: i64) -> ApiResult<()> {
        self.conn().execute(
            "UPDATE recipes SET org_id = ?, visibility = 'org' WHERE id = ? AND org_id IS NULL",
            params![org_id, recipe_id],
        )?;
        Ok(())
    }

    pub fn photo_recipe_id(&self, photo_name: &str) -> ApiResult<Option<i64>> {
        let conn = self.conn();
        let id = conn
            .query_row(
                "SELECT id FROM recipes WHERE photo_name = ?",
                params![photo_name],
                |row| row.get(0),
            )
            .optional()?;
        Ok(id)
    }

    pub fn invite_org(&self, token: &str) -> ApiResult<Option<i64>> {
        let conn = self.conn();
        let org_id = conn
            .query_row(
                "SELECT org_id FROM invites WHERE token = ?",
                params![token],
                |row| row.get(0),
            )
            .optional()?;
        Ok(org_id.flatten())
    }

    pub fn create_invite_for(&self, user_id: i64, org_id: i64) -> ApiResult<String> {
        self.create_join_invite(user_id, org_id, "Guest", "guest")
    }
}

fn add_column(conn: &rusqlite::Connection, table: &str, column: &str, decl: &str) -> ApiResult<()> {
    if column_exists(conn, table, column)? {
        return Ok(());
    }
    conn.execute(
        &format!("ALTER TABLE {table} ADD COLUMN {column} {decl}"),
        [],
    )?;
    Ok(())
}

fn column_exists(conn: &rusqlite::Connection, table: &str, column: &str) -> ApiResult<bool> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let names = stmt.query_map([], |row| row.get::<_, String>(1))?;
    for name in names {
        if name? == column {
            return Ok(true);
        }
    }
    Ok(false)
}
