# Self-host Saveadish

Saveadish is a family recipe book that runs on a server you control. Recipes, photos, logins, and the meal plan stay in that server's data folder.

## What you need

- A Linux server, x86_64 or arm64
- A published Saveadish `main` release on GitHub
- Optional: `yt-dlp` and `ffmpeg` if you want video link imports
- Optional: a recipe reader key if you want photo reading and draft cleanup

## Run it today

The current way to run Saveadish is to build it from this repository.

```bash
cd saveadish
./crates/saveadish-ui/scripts/build-web.sh
DATA_DIR=./data cargo run -p saveadish-server
```

You need Rust and Dioxus CLI 0.7.10. The server listens on port 8000 unless `PORT` is set. Open the server and create the first admin account.

A published GitHub build and a one-command install script are the planned self-host path. They are not in the repository yet. Until that lands, build from source.

The planned install locations are:

| Path | Use |
| --- | --- |
| `/opt/saveadish/bin/saveadish-server` | Server program |
| `/opt/saveadish/web` | Website files |
| `/opt/saveadish/data` | Database, photos, imports, and backups |
| `/etc/saveadish/update.env` | Update settings |

## First visit

The first visit asks you to create the admin account. After that, the admin can add people, family units, categories, and the recipe reader.

Set `public_url` to the address people will open, such as `https://recipes.example`. Invite links use that address.

## Updates

The planned update path is a nightly check of GitHub `main`. See [UPDATES.md](UPDATES.md). That updater is not installed on servers yet.

## Data and backups

Back up `DATA_DIR`. The default is `./data`. That folder holds `recipes.sqlite`, photos, imports, and backups.

The database layout is in [DATABASE.md](DATABASE.md). Import behavior is in [IMPORTERS.md](IMPORTERS.md). The HTTP API is in [`saveadish/API.md`](../saveadish/API.md).

## What stays private

Do not put these in git or in a public backup share:

- `recipes.sqlite`
- Photos
- Reader API keys
- Instagram cookies
- Invite tokens
