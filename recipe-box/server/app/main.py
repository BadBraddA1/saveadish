import json
from pathlib import Path

from fastapi import Depends, FastAPI, File, Form, HTTPException, Request, Response, UploadFile
from fastapi.responses import FileResponse, HTMLResponse, JSONResponse, RedirectResponse
from fastapi.staticfiles import StaticFiles

from . import ai, backup, db, plan, worker
from .config import IMPORT_DIR, MAX_UPLOAD_BYTES, WEB_DIR
from .net import FetchError

app = FastAPI(title="Saveadish")
COOKIE = "rb_session"
OLD_HOST = "familyrecipes.bradd.us"
PUBLIC_HOST = "saveadish.bradd.us"


@app.middleware("http")
async def redirect_old_host(request: Request, call_next):
    host = (request.headers.get("host") or "").split(":")[0].lower()
    if host == OLD_HOST:
        target = f"https://{PUBLIC_HOST}{request.url.path}"
        if request.url.query:
            target += f"?{request.url.query}"
        return RedirectResponse(target, status_code=308)
    response = await call_next(request)
    if not request.url.path.startswith("/api/"):
        response.headers["Cache-Control"] = "no-store"
    return response


@app.on_event("startup")
def startup() -> None:
    db.init()
    worker.start()
    if not db.setting("ai_provider"):
        db.set_setting("ai_provider", "gemini")


def _token(request: Request) -> str | None:
    header = request.headers.get("authorization") or ""
    if header.lower().startswith("bearer "):
        return header.split(" ", 1)[1].strip()
    return request.cookies.get(COOKIE)


def current_user(request: Request) -> dict:
    user = db.session_user(_token(request))
    if not user:
        raise HTTPException(status_code=401, detail="Sign in first.")
    return user


def admin_user(user: dict = Depends(current_user)) -> dict:
    if user["role"] != "admin":
        raise HTTPException(status_code=403, detail="Only the family admin can do that.")
    return user


def _set_session(response: Response, token: str, request: Request) -> None:
    response.set_cookie(
        COOKIE,
        token,
        httponly=True,
        samesite="lax",
        secure=request.url.scheme == "https",
        max_age=60 * 60 * 24 * 30,
        path="/",
    )


@app.get("/api/health")
def health() -> dict:
    return {"ok": True, "name": "Saveadish"}


@app.get("/api/setup")
def setup_status() -> dict:
    db.init()
    return {"needed": db.user_count() == 0}


@app.post("/api/setup")
async def setup(request: Request, response: Response) -> dict:
    db.init()
    if db.user_count() != 0:
        raise HTTPException(status_code=409, detail="This recipe box is already set up.")
    body = await request.json()
    try:
        user = db.create_user(
            body.get("username") or "",
            body.get("display_name") or body.get("username") or "",
            body.get("password") or "",
            role="admin",
        )
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc
    token = db.create_session(user["id"])
    _set_session(response, token, request)
    return {"user": user, "token": token}


@app.post("/api/login")
async def login(request: Request, response: Response) -> dict:
    body = await request.json()
    row = db.get_user_by_username(body.get("username") or "")
    if not row or not db.verify_password(body.get("password") or "", row["password_hash"]):
        raise HTTPException(status_code=401, detail="That username or password did not match.")
    token = db.create_session(row["id"])
    _set_session(response, token, request)
    return {"user": db.get_user(row["id"]), "token": token}


@app.post("/api/logout")
def logout(request: Request, response: Response) -> dict:
    db.delete_session(_token(request))
    response.delete_cookie(COOKIE, path="/")
    return {"ok": True}


@app.get("/api/me")
def me(user: dict = Depends(current_user)) -> dict:
    return {"user": user}


@app.get("/api/recipes")
def recipes(q: str = "", tag: str = "", user: dict = Depends(current_user)) -> dict:
    return {"recipes": db.list_recipes(q, tag), "tags": db.list_tags()}


@app.post("/api/recipes")
async def create_recipe(request: Request, user: dict = Depends(current_user)) -> dict:
    body = await request.json()
    try:
        recipe = db.save_recipe(body, user["id"])
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc
    import_id = body.get("import_id")
    if import_id:
        db.update_import(import_id, status="saved", progress="Saved")
    return {"recipe": recipe}


@app.get("/api/recipes/{recipe_id}")
def read_recipe(recipe_id: int, user: dict = Depends(current_user)) -> dict:
    recipe = db.get_recipe(recipe_id)
    if not recipe:
        raise HTTPException(status_code=404, detail="That recipe is not in the book.")
    return {"recipe": recipe}


@app.put("/api/recipes/{recipe_id}")
async def update_recipe(recipe_id: int, request: Request, user: dict = Depends(current_user)) -> dict:
    body = await request.json()
    try:
        recipe = db.save_recipe(body, user["id"], recipe_id)
    except KeyError as exc:
        raise HTTPException(status_code=404, detail="That recipe is not in the book.") from exc
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc
    return {"recipe": recipe}


@app.delete("/api/recipes/{recipe_id}")
def remove_recipe(recipe_id: int, user: dict = Depends(current_user)) -> dict:
    try:
        db.delete_recipe(recipe_id)
    except KeyError as exc:
        raise HTTPException(status_code=404, detail="That recipe is not in the book.") from exc
    return {"ok": True}


@app.post("/api/recipes/{recipe_id}/cooked")
async def mark_cooked(recipe_id: int, request: Request, user: dict = Depends(current_user)) -> dict:
    body = {}
    if request.headers.get("content-type", "").startswith("application/json"):
        body = await request.json()
    try:
        recipe = plan.log_cook(recipe_id, user["id"], body.get("cooked_on"))
    except KeyError as exc:
        raise HTTPException(status_code=404, detail="That recipe is not in the book.") from exc
    except ValueError as exc:
        raise HTTPException(status_code=400, detail="Use a date like 2026-12-23.") from exc
    return {"recipe": recipe}


@app.get("/api/plan")
def read_plan(week: str = "", user: dict = Depends(current_user)) -> dict:
    try:
        start = plan.parse_day(week or None)
    except ValueError as exc:
        raise HTTPException(status_code=400, detail="Use a week date like 2026-12-20.") from exc
    return {"plan": plan.get_plan(start)}


@app.put("/api/plan/slot")
async def write_slot(request: Request, user: dict = Depends(current_user)) -> dict:
    body = await request.json()
    try:
        start = plan.parse_day(body.get("week_start"))
        recipe_id = body.get("recipe_id")
        if recipe_id in ("", None):
            recipe_id = None
        else:
            recipe_id = int(recipe_id)
        result = plan.set_slot(start, int(body.get("day")), recipe_id)
    except KeyError as exc:
        raise HTTPException(status_code=404, detail="That recipe is not in the book.") from exc
    except (TypeError, ValueError) as exc:
        raise HTTPException(status_code=400, detail=str(exc) or "That meal could not be placed.") from exc
    return {"plan": result}


@app.post("/api/plan/move")
async def move_meal(request: Request, user: dict = Depends(current_user)) -> dict:
    body = await request.json()
    try:
        result = plan.move_slot(
            plan.parse_day(body.get("week_start")),
            int(body.get("from_day")),
            int(body.get("to_day")),
        )
    except (TypeError, ValueError) as exc:
        raise HTTPException(status_code=400, detail=str(exc) or "That meal could not be moved.") from exc
    return {"plan": result}


@app.post("/api/plan/auto")
async def auto_meal_plan(request: Request, user: dict = Depends(current_user)) -> dict:
    body = {}
    if request.headers.get("content-type", "").startswith("application/json"):
        body = await request.json()
    try:
        result = plan.auto_plan(plan.parse_day(body.get("week_start")))
    except ValueError as exc:
        raise HTTPException(status_code=400, detail="Use a week date like 2026-12-20.") from exc
    return {"plan": result}


@app.get("/api/photos/{name}")
def photo(name: str, user: dict = Depends(current_user)):
    try:
        path = db.photo_path(name)
    except ValueError as exc:
        raise HTTPException(status_code=400, detail="Bad photo.") from exc
    if not path.exists():
        raise HTTPException(status_code=404, detail="Photo not found.")
    return FileResponse(path, media_type="image/jpeg")


@app.post("/api/imports")
async def start_import(
    request: Request,
    user: dict = Depends(current_user),
    url: str | None = Form(None),
    text: str | None = Form(None),
    photo: UploadFile | None = File(None),
) -> dict:
    content_type = request.headers.get("content-type", "")
    payload: dict = {}
    kind = ""
    if "application/json" in content_type:
        body = await request.json()
        if body.get("url"):
            kind = "url"
            payload = {"url": body["url"]}
        elif body.get("text"):
            kind = "text"
            payload = {"text": body["text"]}
    elif photo is not None:
        data = await photo.read()
        if len(data) > MAX_UPLOAD_BYTES:
            raise HTTPException(status_code=400, detail="That photo is too large.")
        kind = "photo"
        import_id = db.create_import(user["id"], kind)
        path = IMPORT_DIR / f"{import_id}.upload"
        path.write_bytes(data)
        payload = {"path": str(path)}
        (IMPORT_DIR / f"{import_id}.json").write_text(json.dumps(payload))
        worker.enqueue(import_id)
        return {"import": _public_import(db.get_import(import_id))}
    elif url:
        kind = "url"
        payload = {"url": url}
    elif text:
        kind = "text"
        payload = {"text": text}
    if not kind:
        raise HTTPException(status_code=400, detail="Paste a link, paste text, or choose a photo.")
    import_id = db.create_import(user["id"], kind)
    (IMPORT_DIR / f"{import_id}.json").write_text(json.dumps(payload))
    worker.enqueue(import_id)
    return {"import": _public_import(db.get_import(import_id))}


@app.get("/api/imports/{import_id}")
def read_import(import_id: str, user: dict = Depends(current_user)) -> dict:
    job = db.get_import(import_id)
    if not job or (job["user_id"] != user["id"] and user["role"] != "admin"):
        raise HTTPException(status_code=404, detail="That import was not found.")
    return {"import": _public_import(job)}


@app.get("/api/imports")
def imports(user: dict = Depends(admin_user)) -> dict:
    return {"imports": [_public_import(item) for item in db.list_imports()]}


@app.get("/api/export.json")
def export_json(user: dict = Depends(current_user)):
    return JSONResponse(backup.export_json())


@app.get("/api/recipes/{recipe_id}/print")
def print_recipe(recipe_id: int, user: dict = Depends(current_user)):
    recipe = db.get_recipe(recipe_id)
    if not recipe:
        raise HTTPException(status_code=404, detail="That recipe is not in the book.")
    return HTMLResponse(backup.printable(recipe))


@app.get("/api/backup.zip")
def download_backup(user: dict = Depends(admin_user)):
    data = backup.backup_zip()
    return Response(
        content=data,
        media_type="application/zip",
        headers={"Content-Disposition": "attachment; filename=saveadish-backup.zip"},
    )


@app.get("/api/settings")
def settings(user: dict = Depends(admin_user)) -> dict:
    return {
        "reader": ai.public_reader_status(),
        "public_url": db.setting("public_url"),
        "instagram_cookies_set": bool(db.setting("instagram_cookies")),
    }


@app.put("/api/settings")
async def save_settings(request: Request, user: dict = Depends(admin_user)) -> dict:
    body = await request.json()
    allowed = {
        "ai_provider",
        "gemini_key",
        "gemini_model",
        "openai_key",
        "openai_model",
        "anthropic_key",
        "anthropic_model",
        "local_url",
        "local_model",
        "custom_url",
        "custom_key",
        "custom_model",
        "public_url",
        "instagram_cookies",
        "whisper_model",
    }
    for key, value in body.items():
        if key not in allowed:
            continue
        text = "" if value is None else str(value)
        if key.endswith("_key") and text == "":
            continue
        db.set_setting(key, text)
    if not db.setting("ai_provider"):
        db.set_setting("ai_provider", "gemini")
    return settings(user)


@app.get("/api/users")
def users(user: dict = Depends(admin_user)) -> dict:
    return {"users": db.list_users()}


@app.post("/api/users")
async def add_user(request: Request, user: dict = Depends(admin_user)) -> dict:
    body = await request.json()
    try:
        created = db.create_user(
            body.get("username") or "",
            body.get("display_name") or "",
            body.get("password") or "",
            role="admin" if body.get("role") == "admin" else "member",
        )
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc
    return {"user": created}


@app.post("/api/invites")
def invite(request: Request, user: dict = Depends(admin_user)) -> dict:
    token = db.create_invite(user["id"])
    base = db.setting("public_url") or str(request.base_url).rstrip("/")
    link = f"{base}/invite/{token}"
    return {"token": token, "link": link, "server": base}


@app.get("/api/invites/{token}")
def invite_info(token: str) -> dict:
    row = db.get_invite(token)
    if not row or row["expired"]:
        raise HTTPException(status_code=404, detail="That invite is no longer good.")
    return {"ok": True, "server": db.setting("public_url")}


@app.post("/api/invites/{token}")
async def accept_invite(token: str, request: Request, response: Response) -> dict:
    row = db.get_invite(token)
    if not row or row["expired"]:
        raise HTTPException(status_code=404, detail="That invite is no longer good.")
    body = await request.json()
    try:
        created = db.create_user(
            body.get("username") or "",
            body.get("display_name") or "",
            body.get("password") or "",
        )
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc
    db.use_invite(token, created["id"])
    session = db.create_session(created["id"])
    _set_session(response, session, request)
    return {"user": created, "token": session}


def _public_import(job: dict | None) -> dict | None:
    if not job:
        return None
    draft = job.get("draft")
    if draft and draft.get("photo_name"):
        draft = dict(draft)
        draft["photo_url"] = f"/api/photos/{draft['photo_name']}"
    return {
        "id": job["id"],
        "kind": job["kind"],
        "status": job["status"],
        "progress": job["progress"],
        "error": job["error"],
        "draft": draft,
        "created_at": job["created_at"],
        "display_name": job.get("display_name", ""),
    }


@app.exception_handler(FetchError)
def fetch_error(_request: Request, exc: FetchError):
    return JSONResponse({"detail": str(exc)}, status_code=400)


if WEB_DIR.exists():
    app.mount("/fonts", StaticFiles(directory=WEB_DIR / "fonts"), name="fonts")
    app.mount("/assets", StaticFiles(directory=WEB_DIR), name="assets")


@app.get("/{path:path}")
def spa(path: str):
    index = WEB_DIR / "index.html"
    if index.exists():
        return FileResponse(index)
    return JSONResponse({"detail": "The web recipe book is not installed yet."}, status_code=503)
