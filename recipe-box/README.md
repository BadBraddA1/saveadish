# Saveadish

Self-hosted family recipe box. The Python server keeps the recipes, photos, and logins. The browser book and the phone apps talk to this same server.

The first person to open a new install creates the family admin. After that, people sign in with their own username and password.

## Data folder and backups

Recipes, photos, imports, and settings live in the data folder. That folder is the backup. Copy it somewhere safe.

- Local runs use `recipe-box/data` unless `DATA_DIR` points somewhere else.
- Docker stores the same files in `./data` on the host, mounted at `/data` in the container.

An admin can also download `GET /api/backup.zip`. The zip includes `recipes.sqlite` and the saved photos.

## Recipe reader

The server starts without an AI key. Pasted text still imports with the built-in reader, and a person always reviews the draft before it is saved.

Google Gemini is the preferred reader when a key is set. An admin can add that key on the settings screen. The key stays on the server. The install can also use a local model, OpenAI, Anthropic, or a custom compatible address.

Social video imports need `ffmpeg` and `yt-dlp` on the server. Docker installs both.

## Run locally

Python 3.12 or newer is fine. From `recipe-box`:

```bash
python3 -m venv .venv
source .venv/bin/activate
pip install -r server/requirements.txt
export DATA_DIR="$PWD/data"
cd server
uvicorn app.main:app --host 0.0.0.0 --port 8000
```

Open `http://127.0.0.1:8000`. On first run the book asks you to create the admin account.

Install `ffmpeg` with your system package manager if you want video imports. `yt-dlp` is installed with the Python requirements.

Run the server tests from `recipe-box/server`:

```bash
../.venv/bin/pytest tests
```

## Run with Docker

From `recipe-box`:

```bash
docker compose up --build
```

If that plugin is missing, use `docker-compose up --build`.

Open `http://127.0.0.1:8000`. The container writes recipes to `./data`. Keep that folder when you move or rebuild the container.

A Gemini key is optional. The container starts and serves the recipe book without one.
