# Saveadish website

Dioxus 0.7 web UI for the family recipe book. The Axum server can serve the static build from `crates/saveadish-ui/dist`.

## Build

```sh
source "$HOME/.cargo/env"
# Dioxus CLI 0.7.10 (`dx`). This Mac also has Deno's `dx` on PATH, so call the Dioxus binary directly if needed.
# Example: ~/.local/dioxus-cli-0.7.10/dx bundle --web --release --out-dir dist
dx bundle --web --release --out-dir dist
```

From the crate directory, `--out-dir dist` writes `index.html` into `crates/saveadish-ui/dist`.

If `dx bundle` is unavailable:

```sh
dx build --web --release --package saveadish-ui
# then copy target/dx/saveadish-ui/release/web/public/ to crates/saveadish-ui/dist
```

## Serve

Point the server at the build:

```sh
WEB_DIR="/Users/braddford/orca/workspaces/Brad family/you-are-nuber-2/saveadish/crates/saveadish-ui/dist"
```

The server already looks for `crates/saveadish-ui/dist` when `WEB_DIR` is unset. SPA routes such as `/recipes/1` need `index.html` as the fallback for non-API paths.

The browser sends the `rb_session` cookie (`credentials: include`) and also stores the login token as `rb_token` for `Authorization: Bearer`.
