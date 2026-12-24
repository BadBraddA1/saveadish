import io
import json
import zipfile
from datetime import datetime, timezone

from . import db
from .config import DB_PATH, PHOTO_DIR


def export_json() -> dict:
    recipes = db.list_recipes()
    public = []
    for recipe in recipes:
        item = dict(recipe)
        item.pop("raw_import", None)
        public.append(item)
    return {
        "exported_at": datetime.now(timezone.utc).replace(microsecond=0).isoformat(),
        "recipes": public,
    }


def backup_zip() -> bytes:
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, "w", compression=zipfile.ZIP_DEFLATED) as archive:
        if DB_PATH.exists():
            archive.write(DB_PATH, "recipes.sqlite")
        if PHOTO_DIR.exists():
            for photo in PHOTO_DIR.glob("*.jpg"):
                archive.write(photo, f"photos/{photo.name}")
        archive.writestr("recipes.json", json.dumps(export_json(), indent=2))
    return buffer.getvalue()


def printable(recipe: dict) -> str:
    def items(values):
        return "".join(f"<li>{_escape(value)}</li>" for value in values)

    photo = ""
    if recipe.get("photo_url"):
        photo = f'<img src="{_escape(recipe["photo_url"])}" alt="">'
    source = ""
    if recipe.get("source_url"):
        source = f'<p>Source: <a href="{_escape(recipe["source_url"])}">{_escape(recipe["source_url"])}</a></p>'
    return f"""<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <title>{_escape(recipe["title"])}</title>
  <style>
    body {{ font-family: Georgia, serif; max-width: 720px; margin: 40px auto; color: #1b1b1b; }}
    img {{ width: 100%; max-height: 360px; object-fit: cover; }}
    h1 {{ font-size: 36px; }}
    li {{ margin: 8px 0; font-size: 18px; }}
  </style>
</head>
<body>
  {photo}
  <h1>{_escape(recipe["title"])}</h1>
  <p>{_escape(recipe.get("servings") or "")} {_escape(recipe.get("total_time") or "")}</p>
  <h2>Ingredients</h2>
  <ul>{items(recipe.get("ingredients") or [])}</ul>
  <h2>Steps</h2>
  <ol>{items(recipe.get("steps") or [])}</ol>
  <p>{_escape(recipe.get("notes") or "")}</p>
  {source}
</body>
</html>
"""


def _escape(value: str) -> str:
    return (
        str(value)
        .replace("&", "&amp;")
        .replace("<", "&lt;")
        .replace(">", "&gt;")
        .replace('"', "&quot;")
    )
