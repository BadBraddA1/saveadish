# Saveadish

Saveadish is a self-hosted family recipe book. Recipes, photos, logins, and the meal plan stay on a server the family runs. The current app is the Rust project in `saveadish/`.

This repository keeps the Saveadish code in one place so it can be read, built, and audited together.

## What is in this repository

| Path | What it is |
| --- | --- |
| `saveadish/` | Current app: Rust server, Dioxus website, and the iPhone Xcode project |
| `saveadish/crates/saveadish-server` | Axum server, SQLite storage, logins, meal plan, categories, and sharing |
| `saveadish/crates/saveadish-ui` | Dioxus website |
| `saveadish/crates/saveadish-core` | Shared recipe parsing and serving math |
| `saveadish/ios/` | iPhone app that opens a family server from Xcode |
| `recipe-box/` | Earlier Python server and Expo phone apps, kept for history and audit |
| `saveadish-brand/` | Card-stack mark, enamel colors, and type studies |
| `saveadish-site/` | Coming-soon pages for saveadish.com and saveadish.app |
| `PRODUCT.md` | Product notes from the first plan |

Family recipes, photos, passwords, and API keys are not stored in this repository.

## Current app

The live family book is a Rust server and a Dioxus website. A family unit can keep its own recipes, share a recipe with chosen family units or with everyone on the server, plan one to four meals a day, and sort recipes into categories such as Meals, Appetizers, Sides, and Desserts. Desserts and other non-meal categories stay out of automatic meal planning unless that category is marked for meal planning.

The iPhone project in `saveadish/ios/` is the first Xcode build for phone testing. It asks for the family server address and opens that book. The shared Rust iPhone and Android apps are still ahead.

Import review for links and photos is also still unfinished in the Rust app. Pasted text can be reviewed and saved.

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
