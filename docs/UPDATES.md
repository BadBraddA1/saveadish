# Saveadish updates

The planned update path lets Saveadish servers install a newer build from GitHub `main` once a night, around 3:00 AM Central. The release workflow and updater are not in the repository yet. This page describes how that path is meant to work.

This is the update path for:

- A family's own self-hosted server
- Other people who run Saveadish themselves
- The future hosted service on saveadish.app, where one server update updates everyone using that service

iPhone apps do not update through this path.

## How a release is made

Once the release workflow is added, a push to GitHub `main` will build:

- The Linux server for x86_64 and arm64
- The website

Those files are published as a rolling GitHub release named `main`, with checksums and the commit id. A failed build publishes nothing. Servers keep the last good build.

The website build is not stored in git. Servers download the published website files. They do not need the Dioxus CLI just to stay updated.

## What a server does at night

1. Read the installed commit from its update state file
2. Ask GitHub for the current `main` release commit
3. Stop if they match, if auto-update is off, or if the server is pinned
4. Download the matching archive and check the SHA256 sum
5. Keep the previous server program and website folder
6. Install the new files and restart Saveadish
7. Check `/api/health` and that the homepage includes the website bundle
8. Restore the previous build if either check fails

`DATA_DIR` is never replaced. Recipes, photos, accounts, and settings stay where they are.

If GitHub cannot be reached, or the `main` release is not published yet, the running server is left alone.

## Settings

The updater reads `/etc/saveadish/update.env`.

| Setting | Meaning |
| --- | --- |
| `SAVEADISH_AUTO_UPDATE` | `1` to update, `0` to leave the server alone |
| `SAVEADISH_PIN_COMMIT` | When set, nightly updates are skipped |
| `SAVEADISH_GITHUB_REPO` | GitHub repo, normally `BadBraddA1/saveadish` |
| `SAVEADISH_BIN` | Installed server program |
| `SAVEADISH_WEB_DIR` | Installed website folder |
| `SAVEADISH_STATE_DIR` | Folder for the installed commit |
| `SAVEADISH_SERVICE` | systemd service name |

## Current family server

The live family book is updated today by copying a build from a Mac. The nightly GitHub updater is meant to replace that for the running server, without moving family data out of `/opt/family-recipes/data`.

A laptop copy is still useful while developing. The running server should follow the published GitHub `main` build.
