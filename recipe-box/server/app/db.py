import hashlib
import hmac
import json
import secrets
import sqlite3
import threading
from datetime import datetime, timedelta, timezone
from pathlib import Path

from .config import BACKUP_DIR, DATA_DIR, DB_PATH, IMPORT_DIR, PHOTO_DIR, SESSION_DAYS

_local = threading.local()
_init_lock = threading.Lock()
_initialized = False


def now() -> str:
    return datetime.now(timezone.utc).replace(microsecond=0).isoformat()


def connect() -> sqlite3.Connection:
    conn = getattr(_local, "conn", None)
    if conn is None:
        DATA_DIR.mkdir(parents=True, exist_ok=True)
        PHOTO_DIR.mkdir(parents=True, exist_ok=True)
        IMPORT_DIR.mkdir(parents=True, exist_ok=True)
        BACKUP_DIR.mkdir(parents=True, exist_ok=True)
        conn = sqlite3.connect(DB_PATH, check_same_thread=False)
        conn.row_factory = sqlite3.Row
        conn.execute("PRAGMA foreign_keys = ON")
        conn.execute("PRAGMA journal_mode = WAL")
        _local.conn = conn
    return conn


def init() -> None:
    global _initialized
    with _init_lock:
        if _initialized:
            return
        conn = connect()
        conn.executescript(
            """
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
            """
        )
        conn.commit()
        _initialized = True


def hash_password(password: str) -> str:
    salt = secrets.token_hex(16)
    digest = hashlib.pbkdf2_hmac("sha256", password.encode(), salt.encode(), 210_000)
    return f"pbkdf2${salt}${digest.hex()}"


def verify_password(password: str, stored: str) -> bool:
    try:
        scheme, salt, digest = stored.split("$", 2)
    except ValueError:
        return False
    if scheme != "pbkdf2":
        return False
    check = hashlib.pbkdf2_hmac("sha256", password.encode(), salt.encode(), 210_000).hex()
    return hmac.compare_digest(check, digest)


def user_count() -> int:
    row = connect().execute("SELECT COUNT(*) AS n FROM users").fetchone()
    return int(row["n"])


def create_user(username: str, display_name: str, password: str, role: str = "member") -> dict:
    username = username.strip().lower()
    if not username or not password:
        raise ValueError("A username and password are required.")
    if len(password) < 8:
        raise ValueError("Use a password of at least 8 characters.")
    conn = connect()
    try:
        cur = conn.execute(
            "INSERT INTO users (username, display_name, password_hash, role, created_at) VALUES (?, ?, ?, ?, ?)",
            (username, display_name.strip() or username, hash_password(password), role, now()),
        )
        conn.commit()
    except sqlite3.IntegrityError as exc:
        raise ValueError("That username is already taken.") from exc
    return get_user(cur.lastrowid)


def get_user(user_id: int) -> dict | None:
    row = connect().execute(
        "SELECT id, username, display_name, role, created_at FROM users WHERE id = ?",
        (user_id,),
    ).fetchone()
    return dict(row) if row else None


def get_user_by_username(username: str) -> sqlite3.Row | None:
    return connect().execute(
        "SELECT * FROM users WHERE username = ?",
        (username.strip().lower(),),
    ).fetchone()


def list_users() -> list[dict]:
    rows = connect().execute(
        "SELECT id, username, display_name, role, created_at FROM users ORDER BY display_name"
    ).fetchall()
    return [dict(row) for row in rows]


def create_session(user_id: int) -> str:
    token = secrets.token_urlsafe(32)
    created = datetime.now(timezone.utc)
    expires = created + timedelta(days=SESSION_DAYS)
    conn = connect()
    conn.execute(
        "INSERT INTO sessions (token, user_id, created_at, expires_at) VALUES (?, ?, ?, ?)",
        (token, user_id, created.replace(microsecond=0).isoformat(), expires.replace(microsecond=0).isoformat()),
    )
    conn.commit()
    return token


def session_user(token: str | None) -> dict | None:
    if not token:
        return None
    row = connect().execute(
        """
        SELECT users.id, users.username, users.display_name, users.role, sessions.expires_at
        FROM sessions JOIN users ON users.id = sessions.user_id
        WHERE sessions.token = ?
        """,
        (token,),
    ).fetchone()
    if not row:
        return None
    if row["expires_at"] < now():
        connect().execute("DELETE FROM sessions WHERE token = ?", (token,))
        connect().commit()
        return None
    return {
        "id": row["id"],
        "username": row["username"],
        "display_name": row["display_name"],
        "role": row["role"],
    }


def delete_session(token: str | None) -> None:
    if not token:
        return
    conn = connect()
    conn.execute("DELETE FROM sessions WHERE token = ?", (token,))
    conn.commit()


def setting(key: str, default: str = "") -> str:
    row = connect().execute("SELECT value FROM settings WHERE key = ?", (key,)).fetchone()
    return row["value"] if row else default


def set_setting(key: str, value: str) -> None:
    conn = connect()
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        (key, value),
    )
    conn.commit()


def all_settings() -> dict:
    rows = connect().execute("SELECT key, value FROM settings").fetchall()
    return {row["key"]: row["value"] for row in rows}


def _recipe_payload(recipe_id: int) -> dict | None:
    conn = connect()
    row = conn.execute("SELECT * FROM recipes WHERE id = ?", (recipe_id,)).fetchone()
    if not row:
        return None
    ingredients = [
        item["text"]
        for item in conn.execute(
            "SELECT text FROM ingredients WHERE recipe_id = ? ORDER BY position",
            (recipe_id,),
        )
    ]
    steps = [
        item["text"]
        for item in conn.execute(
            "SELECT text FROM steps WHERE recipe_id = ? ORDER BY position",
            (recipe_id,),
        )
    ]
    tags = [
        item["name"]
        for item in conn.execute(
            """
            SELECT tags.name FROM tags
            JOIN recipe_tags ON recipe_tags.tag_id = tags.id
            WHERE recipe_tags.recipe_id = ?
            ORDER BY tags.name
            """,
            (recipe_id,),
        )
    ]
    data = dict(row)
    data["ingredients"] = ingredients
    data["steps"] = steps
    data["tags"] = tags
    data["photo_url"] = f"/api/photos/{data['photo_name']}" if data["photo_name"] else ""
    cooked = conn.execute(
        "SELECT cooked_on FROM cooks WHERE recipe_id = ? ORDER BY cooked_on DESC, id DESC LIMIT 1",
        (recipe_id,),
    ).fetchone()
    data["last_cooked"] = cooked["cooked_on"] if cooked else ""
    data["days_since_cooked"] = _days_since(data["last_cooked"])
    return data


def _days_since(cooked_on: str) -> int | None:
    if not cooked_on:
        return None
    from datetime import date

    try:
        then = date.fromisoformat(cooked_on)
    except ValueError:
        return None
    return (date.today() - then).days


def list_recipes(query: str = "", tag: str = "") -> list[dict]:
    conn = connect()
    sql = "SELECT id FROM recipes"
    args: list = []
    clauses = []
    if query:
        clauses.append(
            "(title LIKE ? OR notes LIKE ? OR source_name LIKE ? OR id IN (SELECT recipe_id FROM ingredients WHERE text LIKE ?))"
        )
        like = f"%{query}%"
        args.extend([like, like, like, like])
    if tag:
        clauses.append(
            "id IN (SELECT recipe_id FROM recipe_tags JOIN tags ON tags.id = recipe_tags.tag_id WHERE tags.name = ?)"
        )
        args.append(tag)
    if clauses:
        sql += " WHERE " + " AND ".join(clauses)
    sql += " ORDER BY updated_at DESC"
    ids = [row["id"] for row in conn.execute(sql, args)]
    return [_recipe_payload(recipe_id) for recipe_id in ids]


def get_recipe(recipe_id: int) -> dict | None:
    return _recipe_payload(recipe_id)


def _clean_lines(values) -> list[str]:
    if isinstance(values, str):
        values = values.splitlines()
    lines = []
    for value in values or []:
        text = str(value).strip()
        if text:
            lines.append(text)
    return lines


def _set_tags(conn: sqlite3.Connection, recipe_id: int, tags) -> None:
    conn.execute("DELETE FROM recipe_tags WHERE recipe_id = ?", (recipe_id,))
    for raw in tags or []:
        name = str(raw).strip().lower()
        if not name:
            continue
        conn.execute("INSERT OR IGNORE INTO tags (name) VALUES (?)", (name,))
        tag_id = conn.execute("SELECT id FROM tags WHERE name = ?", (name,)).fetchone()["id"]
        conn.execute(
            "INSERT OR IGNORE INTO recipe_tags (recipe_id, tag_id) VALUES (?, ?)",
            (recipe_id, tag_id),
        )


def save_recipe(data: dict, user_id: int, recipe_id: int | None = None) -> dict:
    title = str(data.get("title") or "").strip()
    if not title:
        raise ValueError("Give the recipe a title before saving.")
    ingredients = _clean_lines(data.get("ingredients"))
    steps = _clean_lines(data.get("steps"))
    photo_name = str(data.get("photo_name") or "").strip()
    if photo_name and ("/" in photo_name or "\\" in photo_name or photo_name.startswith(".")):
        raise ValueError("That photo name is not allowed.")
    fields = {
        "title": title,
        "servings": str(data.get("servings") or "").strip(),
        "prep_time": str(data.get("prep_time") or "").strip(),
        "cook_time": str(data.get("cook_time") or "").strip(),
        "total_time": str(data.get("total_time") or "").strip(),
        "notes": str(data.get("notes") or "").strip(),
        "source_url": str(data.get("source_url") or "").strip(),
        "source_name": str(data.get("source_name") or "").strip(),
        "raw_import": str(data.get("raw_import") or ""),
        "photo_name": photo_name,
    }
    conn = connect()
    stamp = now()
    if recipe_id is None:
        cur = conn.execute(
            """
            INSERT INTO recipes (
              title, servings, prep_time, cook_time, total_time, notes,
              source_url, source_name, raw_import, photo_name, created_by, created_at, updated_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            """,
            (
                fields["title"],
                fields["servings"],
                fields["prep_time"],
                fields["cook_time"],
                fields["total_time"],
                fields["notes"],
                fields["source_url"],
                fields["source_name"],
                fields["raw_import"],
                fields["photo_name"],
                user_id,
                stamp,
                stamp,
            ),
        )
        recipe_id = cur.lastrowid
    else:
        existing = conn.execute("SELECT id FROM recipes WHERE id = ?", (recipe_id,)).fetchone()
        if not existing:
            raise KeyError("Recipe not found.")
        conn.execute(
            """
            UPDATE recipes SET
              title = ?, servings = ?, prep_time = ?, cook_time = ?, total_time = ?,
              notes = ?, source_url = ?, source_name = ?, raw_import = ?, photo_name = ?, updated_at = ?
            WHERE id = ?
            """,
            (
                fields["title"],
                fields["servings"],
                fields["prep_time"],
                fields["cook_time"],
                fields["total_time"],
                fields["notes"],
                fields["source_url"],
                fields["source_name"],
                fields["raw_import"],
                fields["photo_name"],
                stamp,
                recipe_id,
            ),
        )
        conn.execute("DELETE FROM ingredients WHERE recipe_id = ?", (recipe_id,))
        conn.execute("DELETE FROM steps WHERE recipe_id = ?", (recipe_id,))
    for index, text in enumerate(ingredients):
        conn.execute(
            "INSERT INTO ingredients (recipe_id, position, text) VALUES (?, ?, ?)",
            (recipe_id, index, text),
        )
    for index, text in enumerate(steps):
        conn.execute(
            "INSERT INTO steps (recipe_id, position, text) VALUES (?, ?, ?)",
            (recipe_id, index, text),
        )
    _set_tags(conn, recipe_id, data.get("tags") or [])
    conn.commit()
    return _recipe_payload(recipe_id)


def delete_recipe(recipe_id: int) -> None:
    conn = connect()
    row = conn.execute("SELECT photo_name FROM recipes WHERE id = ?", (recipe_id,)).fetchone()
    if not row:
        raise KeyError("Recipe not found.")
    conn.execute("DELETE FROM recipes WHERE id = ?", (recipe_id,))
    conn.commit()
    photo = row["photo_name"]
    if photo:
        still_used = conn.execute(
            "SELECT 1 FROM recipes WHERE photo_name = ? LIMIT 1", (photo,)
        ).fetchone()
        if not still_used:
            path = PHOTO_DIR / photo
            if path.exists():
                path.unlink()


def list_tags() -> list[str]:
    rows = connect().execute(
        """
        SELECT tags.name, COUNT(recipe_tags.recipe_id) AS n
        FROM tags JOIN recipe_tags ON recipe_tags.tag_id = tags.id
        GROUP BY tags.id
        ORDER BY tags.name
        """
    ).fetchall()
    return [row["name"] for row in rows]


def create_import(user_id: int, kind: str) -> str:
    import_id = secrets.token_urlsafe(12)
    stamp = now()
    conn = connect()
    conn.execute(
        """
        INSERT INTO imports (id, user_id, kind, status, progress, created_at, updated_at)
        VALUES (?, ?, ?, 'queued', 'Waiting to start', ?, ?)
        """,
        (import_id, user_id, kind, stamp, stamp),
    )
    conn.commit()
    return import_id


def update_import(import_id: str, **fields) -> None:
    if not fields:
        return
    fields["updated_at"] = now()
    assignments = ", ".join(f"{key} = ?" for key in fields)
    values = list(fields.values()) + [import_id]
    conn = connect()
    conn.execute(f"UPDATE imports SET {assignments} WHERE id = ?", values)
    conn.commit()


def get_import(import_id: str) -> dict | None:
    row = connect().execute("SELECT * FROM imports WHERE id = ?", (import_id,)).fetchone()
    if not row:
        return None
    data = dict(row)
    data["draft"] = json.loads(data["draft_json"]) if data["draft_json"] else None
    return data


def list_imports(limit: int = 40) -> list[dict]:
    rows = connect().execute(
        """
        SELECT imports.*, users.display_name
        FROM imports JOIN users ON users.id = imports.user_id
        ORDER BY imports.created_at DESC
        LIMIT ?
        """,
        (limit,),
    ).fetchall()
    out = []
    for row in rows:
        item = dict(row)
        item["draft"] = json.loads(item["draft_json"]) if item["draft_json"] else None
        out.append(item)
    return out


def create_invite(user_id: int) -> str:
    token = secrets.token_urlsafe(18)
    created = datetime.now(timezone.utc)
    expires = created + timedelta(days=14)
    conn = connect()
    conn.execute(
        "INSERT INTO invites (token, created_by, created_at, expires_at) VALUES (?, ?, ?, ?)",
        (
            token,
            user_id,
            created.replace(microsecond=0).isoformat(),
            expires.replace(microsecond=0).isoformat(),
        ),
    )
    conn.commit()
    return token


def get_invite(token: str) -> dict | None:
    row = connect().execute("SELECT * FROM invites WHERE token = ?", (token,)).fetchone()
    if not row:
        return None
    data = dict(row)
    data["expired"] = data["expires_at"] < now() or data["used_by"] is not None
    return data


def use_invite(token: str, user_id: int) -> None:
    conn = connect()
    conn.execute("UPDATE invites SET used_by = ? WHERE token = ?", (user_id, token))
    conn.commit()


def photo_path(name: str) -> Path:
    if not name or "/" in name or "\\" in name or name.startswith("."):
        raise ValueError("Bad photo name.")
    return PHOTO_DIR / name
