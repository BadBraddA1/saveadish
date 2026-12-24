import os
import sys
import tempfile
from pathlib import Path

# Bind a throwaway data folder before the app modules read DATA_DIR.
_TEST_DATA = Path(tempfile.mkdtemp(prefix="family-recipes-test-"))
os.environ["DATA_DIR"] = str(_TEST_DATA)

SERVER_ROOT = Path(__file__).resolve().parents[1]
if str(SERVER_ROOT) not in sys.path:
    sys.path.insert(0, str(SERVER_ROOT))

import pytest
from fastapi.testclient import TestClient

from app import db
from app.config import DATA_DIR, IMPORT_DIR, PHOTO_DIR
from app.main import app

TEST_PASSWORD = "family-test-pass"


def _wipe_data() -> None:
    db.init()
    conn = db.connect()
    for table in (
        "recipe_tags",
        "ingredients",
        "steps",
        "recipes",
        "tags",
        "imports",
        "sessions",
        "invites",
        "cooks",
        "meal_slots",
        "users",
        "settings",
    ):
        conn.execute(f"DELETE FROM {table}")
    conn.commit()
    for folder in (PHOTO_DIR, IMPORT_DIR):
        if folder.exists():
            for path in folder.iterdir():
                if path.is_file():
                    path.unlink()
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    PHOTO_DIR.mkdir(parents=True, exist_ok=True)
    IMPORT_DIR.mkdir(parents=True, exist_ok=True)


@pytest.fixture
def client():
    _wipe_data()
    with TestClient(app) as test_client:
        yield test_client
    _wipe_data()


@pytest.fixture
def admin(client):
    response = client.post(
        "/api/setup",
        json={
            "username": "adin",
            "display_name": "Adin",
            "password": TEST_PASSWORD,
        },
    )
    assert response.status_code == 200, response.text
    token = response.json()["token"]
    client.headers["Authorization"] = f"Bearer {token}"
    return {"token": token, "user": response.json()["user"]}


def wait_for_import(client: TestClient, import_id: str, timeout: float = 8.0) -> dict:
    import time

    deadline = time.time() + timeout
    last = None
    while time.time() < deadline:
        response = client.get(f"/api/imports/{import_id}")
        assert response.status_code == 200, response.text
        last = response.json()["import"]
        if last["status"] in {"review", "failed", "saved"}:
            return last
        time.sleep(0.05)
    raise AssertionError(f"Import {import_id} did not finish: {last}")
