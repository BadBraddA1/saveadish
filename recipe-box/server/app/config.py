import os
from pathlib import Path

DATA_DIR = Path(os.environ.get("DATA_DIR", Path(__file__).resolve().parents[2] / "data"))
DB_PATH = DATA_DIR / "recipes.sqlite"
PHOTO_DIR = DATA_DIR / "photos"
IMPORT_DIR = DATA_DIR / "imports"
BACKUP_DIR = DATA_DIR / "backups"
WEB_DIR = Path(__file__).resolve().parents[1] / "web"

SESSION_DAYS = 30
MAX_HTML_BYTES = 4_000_000
MAX_IMAGE_BYTES = 12_000_000
MAX_UPLOAD_BYTES = 20_000_000

GEMINI_MODEL = os.environ.get("GEMINI_MODEL", "gemini-3.8-flash")
USER_AGENT = (
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) "
    "AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 "
    "Saveadish/1.0"
)
