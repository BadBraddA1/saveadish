import io
import zipfile
from pathlib import Path

from PIL import Image

from app.config import PHOTO_DIR
from tests.conftest import TEST_PASSWORD, wait_for_import

FIXTURES = Path(__file__).resolve().parent / "fixtures"
PASTED_SOUP = """Tomato Soup

Ingredients
2 cups tomatoes
1 cup water

Steps
Simmer the tomatoes.
Serve hot.
"""


def test_first_run_setup(client):
    status = client.get("/api/setup")
    assert status.status_code == 200
    assert status.json() == {"needed": True}

    created = client.post(
        "/api/setup",
        json={
            "username": "adin",
            "display_name": "Adin",
            "password": TEST_PASSWORD,
        },
    )
    assert created.status_code == 200
    body = created.json()
    assert body["user"]["username"] == "adin"
    assert body["user"]["role"] == "admin"
    assert body["token"]
    assert created.cookies.get("rb_session")

    again = client.get("/api/setup")
    assert again.json() == {"needed": False}

    second = client.post(
        "/api/setup",
        json={
            "username": "nina",
            "display_name": "Nina",
            "password": TEST_PASSWORD,
        },
    )
    assert second.status_code == 409


def test_login(client, admin):
    client.headers.pop("Authorization", None)
    client.cookies.clear()

    denied = client.post(
        "/api/login",
        json={"username": "adin", "password": "wrong-password"},
    )
    assert denied.status_code == 401

    logged_in = client.post(
        "/api/login",
        json={"username": "adin", "password": TEST_PASSWORD},
    )
    assert logged_in.status_code == 200
    body = logged_in.json()
    assert body["user"]["username"] == "adin"
    assert body["token"]
    assert logged_in.cookies.get("rb_session")

    me = client.get("/api/me")
    assert me.status_code == 200
    assert me.json()["user"]["display_name"] == "Adin"


def test_unauthenticated_recipe_list_returns_401(client, admin):
    client.headers.pop("Authorization", None)
    client.cookies.clear()
    response = client.get("/api/recipes")
    assert response.status_code == 401
    assert response.json()["detail"]


def test_create_list_search_recipe(client, admin):
    soup = client.post(
        "/api/recipes",
        json={
            "title": "Tomato Soup",
            "ingredients": ["2 cups tomatoes", "1 cup water"],
            "steps": ["Simmer the tomatoes.", "Serve hot."],
            "tags": ["soup"],
        },
    )
    assert soup.status_code == 200
    assert soup.json()["recipe"]["title"] == "Tomato Soup"

    bread = client.post(
        "/api/recipes",
        json={
            "title": "Skillet Cornbread",
            "ingredients": ["1 cup cornmeal"],
            "steps": ["Bake until golden."],
            "tags": ["bread"],
        },
    )
    assert bread.status_code == 200

    listed = client.get("/api/recipes")
    assert listed.status_code == 200
    titles = {item["title"] for item in listed.json()["recipes"]}
    assert titles == {"Tomato Soup", "Skillet Cornbread"}
    assert set(listed.json()["tags"]) == {"bread", "soup"}

    search = client.get("/api/recipes", params={"q": "tomato"})
    assert search.status_code == 200
    found = search.json()["recipes"]
    assert [item["title"] for item in found] == ["Tomato Soup"]

    tagged = client.get("/api/recipes", params={"tag": "bread"})
    assert [item["title"] for item in tagged.json()["recipes"]] == ["Skillet Cornbread"]


def test_review_before_save_pasted_text_heuristic(client, admin):
    started = client.post("/api/imports", json={"text": PASTED_SOUP})
    assert started.status_code == 200, started.text
    job = started.json()["import"]
    assert job["kind"] == "text"
    assert job["status"] in {"queued", "running", "review"}

    finished = wait_for_import(client, job["id"])
    assert finished["status"] == "review", finished
    draft = finished["draft"]
    assert draft["title"] == "Tomato Soup"
    assert "2 cups tomatoes" in draft["ingredients"]
    assert draft["steps"]
    assert draft["source_name"] == "Pasted text"

    listed = client.get("/api/recipes")
    assert listed.json()["recipes"] == []

    saved = client.post(
        "/api/recipes",
        json={**draft, "import_id": job["id"]},
    )
    assert saved.status_code == 200, saved.text
    assert saved.json()["recipe"]["title"] == "Tomato Soup"

    after = client.get(f"/api/imports/{job['id']}")
    assert after.json()["import"]["status"] == "saved"
    titles = [item["title"] for item in client.get("/api/recipes").json()["recipes"]]
    assert titles == ["Tomato Soup"]


def test_import_json_and_multipart_both_work(client, admin):
    json_started = client.post("/api/imports", json={"text": PASTED_SOUP})
    assert json_started.status_code == 200, json_started.text
    json_job = wait_for_import(client, json_started.json()["import"]["id"])
    assert json_job["status"] == "review", json_job
    assert json_job["draft"]["title"] == "Tomato Soup"

    form_started = client.post(
        "/api/imports",
        data={"text": "Oatmeal\n\nIngredients\n1 cup oats\n\nSteps\nCook the oats."},
    )
    assert form_started.status_code == 200, form_started.text
    form_job = wait_for_import(client, form_started.json()["import"]["id"])
    assert form_job["status"] == "review", form_job
    assert form_job["draft"]["title"] == "Oatmeal"
    assert form_job["draft"]["ingredients"] == ["1 cup oats"]


def test_backup_zip_contains_sqlite(client, admin):
    created = client.post(
        "/api/recipes",
        json={
            "title": "Tomato Soup",
            "ingredients": ["2 cups tomatoes"],
            "steps": ["Simmer."],
        },
    )
    assert created.status_code == 200

    backup = client.get("/api/backup.zip")
    assert backup.status_code == 200
    assert backup.headers["content-type"].startswith("application/zip")
    archive = zipfile.ZipFile(io.BytesIO(backup.content))
    names = archive.namelist()
    assert "recipes.sqlite" in names
    sqlite_bytes = archive.read("recipes.sqlite")
    assert sqlite_bytes.startswith(b"SQLite format 3")


def test_ssrf_rejects_loopback_urls(client, admin):
    for url in ("http://127.0.0.1/recipe", "http://localhost/recipe"):
        started = client.post("/api/imports", json={"url": url})
        assert started.status_code == 200, started.text
        finished = wait_for_import(client, started.json()["import"]["id"])
        assert finished["status"] == "failed", finished
        error = (finished.get("error") or "").lower()
        assert "public" in error or "private" in error


def test_photos_require_auth_and_same_origin_cookie_works(client, admin):
    PHOTO_DIR.mkdir(parents=True, exist_ok=True)
    image = Image.new("RGB", (12, 12), (180, 40, 40))
    image.save(PHOTO_DIR / "stew.jpg", format="JPEG")

    token = admin["token"]
    client.headers.pop("Authorization", None)
    client.cookies.clear()
    denied = client.get("/api/photos/stew.jpg")
    assert denied.status_code == 401

    bearer = client.get(
        "/api/photos/stew.jpg",
        headers={"Authorization": f"Bearer {token}"},
    )
    assert bearer.status_code == 200
    assert bearer.headers["content-type"].startswith("image/jpeg")

    # Browser <img> tags cannot set Authorization, but a same-origin GET
    # sends the httponly rb_session cookie set at login (SameSite=Lax).
    login = client.post(
        "/api/login",
        json={"username": "adin", "password": TEST_PASSWORD},
    )
    assert login.status_code == 200
    assert client.cookies.get("rb_session")
    cookie_photo = client.get("/api/photos/stew.jpg")
    assert cookie_photo.status_code == 200
    assert cookie_photo.headers["content-type"].startswith("image/jpeg")


def test_website_import_from_saved_html_fixture(client, admin, monkeypatch):
    html = (FIXTURES / "tomato-soup.html").read_text()

    def fake_fetch_html(url: str):
        return html, url

    monkeypatch.setattr("app.website.fetch_html", fake_fetch_html)
    monkeypatch.setattr("app.website.save_remote_image", lambda url: "")

    started = client.post(
        "/api/imports",
        json={"url": "https://recipes.example/tomato-soup"},
    )
    assert started.status_code == 200, started.text
    finished = wait_for_import(client, started.json()["import"]["id"])
    assert finished["status"] == "review", finished
    draft = finished["draft"]
    assert draft["title"] == "Tomato Soup"
    assert draft["ingredients"] == ["2 cups tomatoes", "1 cup water"]
    assert draft["steps"] == ["Simmer the tomatoes.", "Serve hot."]
    assert client.get("/api/recipes").json()["recipes"] == []


def test_meal_plan_logs_cooks_and_fills_stale_recipes(client, admin):
    soup = client.post(
        "/api/recipes",
        json={"title": "Tomato Soup", "ingredients": ["tomatoes"], "steps": ["Simmer."]},
    ).json()["recipe"]
    bread = client.post(
        "/api/recipes",
        json={"title": "Cornbread", "ingredients": ["cornmeal"], "steps": ["Bake."]},
    ).json()["recipe"]

    cooked = client.post(f"/api/recipes/{soup['id']}/cooked", json={"cooked_on": "2026-12-01"})
    assert cooked.status_code == 200, cooked.text
    assert cooked.json()["recipe"]["last_cooked"] == "2026-12-01"

    plan = client.get("/api/plan", params={"week": "2026-12-23"}).json()["plan"]
    assert plan["week_start"] == "2026-12-20"
    assert len(plan["days"]) == 7
    titles = [item["title"] for item in plan["suggestions"]]
    assert "Tomato Soup" in titles
    assert "Cornbread" in titles
    assert "have not cooked this in" in next(item["reason"] for item in plan["suggestions"] if item["title"] == "Tomato Soup")

    placed = client.put(
        "/api/plan/slot",
        json={"week_start": plan["week_start"], "day": 1, "recipe_id": bread["id"]},
    )
    assert placed.status_code == 200, placed.text
    moved = client.post(
        "/api/plan/move",
        json={"week_start": plan["week_start"], "from_day": 1, "to_day": 3},
    )
    days = {item["day"]: item["recipe"] for item in moved.json()["plan"]["days"]}
    assert days[1] is None
    assert days[3]["title"] == "Cornbread"

    filled = client.post("/api/plan/auto", json={"week_start": plan["week_start"]}).json()["plan"]
    planned = [item["recipe"]["title"] for item in filled["days"] if item["recipe"]]
    assert "Cornbread" in planned
    assert "Tomato Soup" in planned
    assert filled["days"][3]["recipe"]["title"] == "Cornbread"
