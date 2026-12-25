# Saveadish

Saveadish is a self-hosted family recipe book. Recipes, photos, logins, and the meal plan stay on a server the family runs. The current app is the Rust project in `saveadish/`.

This repository keeps the Saveadish code in one place so it can be read, built, and audited together.

## What is in this repository

| Path | What it is |
| --- | --- |
| `saveadish/` | Current app: Rust server, Dioxus website, and the iPhone Xcode project |
| `saveadish/crates/saveadish-server` | Axum server, SQLite storage, logins, meal plan, grocery list, categories, and sharing |
| `saveadish/crates/saveadish-ui` | Dioxus website |
| `saveadish/crates/saveadish-core` | Shared recipe parsing and serving math |
| `saveadish/ios/` | iPhone app that opens a family server from Xcode |
| `recipe-box/` | Earlier Python server and Expo phone apps, kept for history and audit |
| `saveadish-brand/` | Card-stack mark, enamel colors, and type studies |
| `saveadish-site/` | Public show-off site for saveadish.com and saveadish.app |
| `PRODUCT.md` | Product notes from the first plan |

Family recipes, photos, passwords, and API keys are not stored in this repository.

## For people running their own server

| Document | What it explains |
| --- | --- |
| [docs/SELF-HOST.md](docs/SELF-HOST.md) | Install a published build, keep data, and turn updates on or off |
| [docs/UPDATES.md](docs/UPDATES.md) | Nightly updates from GitHub `main` |
| [docs/DATABASE.md](docs/DATABASE.md) | SQLite tables and the data folder |
| [docs/IMPORTERS.md](docs/IMPORTERS.md) | Link, paste, photo, and video imports |
| [saveadish/API.md](saveadish/API.md) | HTTP API used by the website and phone apps |

## Current app

The live family book is a Rust server and a Dioxus website. A family unit can keep its own recipes, share a recipe with chosen family units or with everyone on the server, plan one to four meals a day, and sort recipes into categories such as Meals, Appetizers, Sides, and Desserts. Desserts and other non-meal categories stay out of automatic meal planning unless that category is marked for meal planning. Each family unit also has one shared grocery list. People can type how many, the item, and the store, check items off, and optionally copy this week's planned meals onto the list.

The iPhone project in `saveadish/ios/` is the first Xcode build for phone testing. It asks for the family server address and opens that book. A one-time invite link on the server's public address can open the installed app, fill in that server, and leave only a password to enter. The shared Rust iPhone and Android apps are still ahead.

A link, a photo, or pasted text opens a review screen before the recipe is saved. Website pages are read from the recipe card when the page has one. Photos and harder links use the recipe reader set on the server.

## Run the server

You need Rust and the Dioxus CLI 0.7.10.

```bash
cd saveadish
./crates/saveadish-ui/scripts/build-web.sh
DATA_DIR=./data cargo run -p saveadish-server
```

The server listens on port 8000. Open `http://127.0.0.1:8000`. The first visit asks you to create the admin account.

`DATA_DIR` holds `recipes.sqlite`, photos, imports, and backups. That folder is the backup. It is ignored by git.

Optional settings:

- `PORT` changes the listen port
- `WEB_DIR` points at a built website, otherwise the server looks for `crates/saveadish-ui/dist`

## Test

```bash
cd saveadish
cargo test -p saveadish-core
cargo test -p saveadish-server -- --test-threads=1
```

## iPhone

Open `saveadish/ios/Saveadish.xcodeproj` in Xcode, choose a connected iPhone, and run. The app bundle id is `us.saveadish.app`. On first launch, enter the family server, for example `https://saveadish.example`.

## Earlier Python app

`recipe-box/` is the first Saveadish server and the Expo phone apps. The current family server runs the Rust app in `saveadish/`. The Python tree stays here so the earlier code can still be read.

## License

Saveadish source is under the MIT License. See `LICENSE`.

Bundled fonts keep their own licenses. See `saveadish-brand/fonts/NOTICE.md`.
