# Self-host Saveadish

Saveadish is a family recipe book that runs on a server you control. Recipes, photos, logins, and the meal plan stay in that server's data folder.

## What you need

- A Linux server, x86_64 or arm64, with systemd
- A published Saveadish `main` release on GitHub
- Optional: `yt-dlp` and `ffmpeg` if you want video link imports
- Optional: a recipe reader key if you want photo reading and draft cleanup

## Install from a published build

The install script downloads the current GitHub `main` build, checks its checksum, installs the server and website, and turns on nightly updates.

```bash
git clone https://github.com/BadBraddA1/saveadish.git saveadish-src
cd saveadish-src/saveadish
sudo ./scripts/install-server.sh
```

Then open the server and create the first admin account.

Default locations:

| Path | Use |
| --- | --- |
| `/opt/saveadish/bin/saveadish-server` | Server program |
| `/opt/saveadish/web` | Website files |
| `/opt/saveadish/data` | Database, photos, imports, and backups |
| `/opt/saveadish/update-state` | Installed commit |
| `/etc/saveadish/update.env` | Update settings |

The server listens on port 8000 unless `PORT` is set.

Nightly updates are on after that install. The server checks GitHub `main` around 3:00 AM Central.

## Build from source

Use this when you are changing the code.

```bash
cd saveadish
./crates/saveadish-ui/scripts/build-web.sh
DATA_DIR=./data cargo run -p saveadish-server
```

You need Rust and Dioxus CLI 0.7.10 for that path.

## First visit

The first visit asks you to create the admin account. After that, the admin can add people, family units, categories, and the recipe reader.

Set `public_url` to the address people will open, such as `https://recipes.example`. Invite links use that address.

## Updates

See [UPDATES.md](UPDATES.md).

To turn updates off:

```bash
sudoedit /etc/saveadish/update.env
```

Set `SAVEADISH_AUTO_UPDATE=0`.

To keep the current build and skip nightly updates, set `SAVEADISH_PIN_COMMIT` to the installed commit.

To check once by hand:

```bash
sudo /opt/saveadish/scripts/self-update.sh
```

## Data and backups

Back up `/opt/saveadish/data`, or whatever `DATA_DIR` you set. That folder holds `recipes.sqlite`, photos, imports, and backups.

The database layout is in [DATABASE.md](DATABASE.md). Import behavior is in [IMPORTERS.md](IMPORTERS.md). The HTTP API is in [`saveadish/API.md`](../saveadish/API.md).

## What stays private

Do not put these in git or in a public backup share:

- `recipes.sqlite`
- Photos
- Reader API keys
- Instagram cookies
- Invite tokens
