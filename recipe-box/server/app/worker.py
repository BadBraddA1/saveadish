import json
import queue
import threading
from pathlib import Path

from . import ai, db
from .config import IMPORT_DIR, PHOTO_DIR
from .net import FetchError
from .parse import heuristic_recipe, normalize_draft
from .photos import save_image_bytes
from .social import import_photo_file, import_social
from .website import import_website, is_social

_jobs: queue.Queue = queue.Queue()
_started = False


def start() -> None:
    global _started
    if _started:
        return
    thread = threading.Thread(target=_loop, name="import-worker", daemon=True)
    thread.start()
    _started = True


def enqueue(import_id: str) -> None:
    start()
    _jobs.put(import_id)


def _progress(import_id: str, message: str) -> None:
    db.update_import(import_id, status="running", progress=message)


def _loop() -> None:
    while True:
        import_id = _jobs.get()
        try:
            run_import(import_id)
        except Exception as exc:
            db.update_import(import_id, status="failed", progress="", error=str(exc) or "Import failed.")
        finally:
            _jobs.task_done()


def run_import(import_id: str) -> None:
    job = db.get_import(import_id)
    if not job:
        return
    payload_path = IMPORT_DIR / f"{import_id}.json"
    payload = json.loads(payload_path.read_text()) if payload_path.exists() else {}
    kind = job["kind"]
    _progress(import_id, "Starting the import")
    try:
        if kind == "url":
            draft = _import_url(import_id, payload.get("url") or "")
        elif kind == "text":
            draft = _import_text(import_id, payload.get("text") or "")
        elif kind == "photo":
            draft = _import_photo(import_id, payload.get("path") or "")
        else:
            raise FetchError("That import type is not supported.")
    except FetchError as exc:
        db.update_import(import_id, status="failed", progress="", error=str(exc))
        return
    db.update_import(
        import_id,
        status="review",
        progress="Ready to review",
        error="",
        draft_json=json.dumps(draft),
    )


def _maybe_clean(import_id: str, draft: dict, image: bytes | None = None) -> dict:
    if not ai.reader_ready():
        return draft
    label = "Cleaning up with Google" if ai.reader_config()["provider"] == "gemini" else "Cleaning up the recipe"
    _progress(import_id, label)
    source = draft.get("raw_import") or "\n".join(
        [draft.get("title") or "", *(draft.get("ingredients") or []), *(draft.get("steps") or [])]
    )
    try:
        cleaned = ai.read_recipe(source[:20_000], image=image, fallback=draft)
    except Exception:
        draft.setdefault("warnings", []).append(
            "The reader could not clean this up. Edit the recipe on this screen before saving."
        )
        return draft
    cleaned["source_url"] = draft.get("source_url") or cleaned.get("source_url") or ""
    cleaned["source_name"] = draft.get("source_name") or cleaned.get("source_name") or ""
    cleaned["raw_import"] = draft.get("raw_import") or ""
    cleaned["photo_name"] = draft.get("photo_name") or ""
    return cleaned


def _import_url(import_id: str, url: str) -> dict:
    url = url.strip()
    if not url:
        raise FetchError("Paste a link first.")
    if is_social(url):
        draft = import_social(url, lambda message: _progress(import_id, message))
        return _maybe_clean(import_id, draft)
    _progress(import_id, "Reading the recipe page")
    draft = import_website(url)
    messy = not draft.get("ingredients") or not draft.get("steps") or not draft.get("title")
    if messy:
        return _maybe_clean(import_id, draft)
    return draft


def _import_text(import_id: str, text: str) -> dict:
    text = text.strip()
    if not text:
        raise FetchError("Paste the recipe text first.")
    _progress(import_id, "Reading the pasted text")
    draft = heuristic_recipe(text)
    draft["source_name"] = "Pasted text"
    return _maybe_clean(import_id, draft)


def _import_photo(import_id: str, path: str) -> dict:
    photo_path = Path(path)
    if not photo_path.exists():
        raise FetchError("The photo did not arrive. Try again.")
    _progress(import_id, "Saving the photo")
    image, photo_name = import_photo_file(photo_path)
    draft = normalize_draft(
        {
            "title": "",
            "photo_name": photo_name,
            "source_name": "Photo",
            "raw_import": "",
            "warnings": ["Read the photo on the review screen and fill in anything the reader missed."],
        }
    )
    if not ai.reader_ready():
        draft["warnings"].append("No recipe reader is set, so type what the photo says.")
        return draft
    return _maybe_clean(import_id, draft, image=image)
