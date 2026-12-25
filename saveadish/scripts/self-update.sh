#!/usr/bin/env bash
# Install a newer Saveadish main build from GitHub. Family data is never replaced.
set -euo pipefail

CONFIG="${SAVEADISH_UPDATE_CONFIG:-/etc/saveadish/update.env}"
if [[ -f "$CONFIG" ]]; then
  set -a
  # shellcheck disable=SC1090
  source "$CONFIG"
  set +a
fi

AUTO_UPDATE="${SAVEADISH_AUTO_UPDATE:-1}"
PIN_COMMIT="${SAVEADISH_PIN_COMMIT:-}"
REPO="${SAVEADISH_GITHUB_REPO:-BadBraddA1/saveadish}"
BIN="${SAVEADISH_BIN:-/opt/saveadish/bin/saveadish-server}"
WEB_DIR="${SAVEADISH_WEB_DIR:-/opt/saveadish/web}"
STATE_DIR="${SAVEADISH_STATE_DIR:-/opt/saveadish/update-state}"
SERVICE="${SAVEADISH_SERVICE:-saveadish}"
HEALTH_URL="${SAVEADISH_HEALTH_URL:-http://127.0.0.1:8000/api/health}"
HOME_URL="${SAVEADISH_HOME_URL:-http://127.0.0.1:8000/}"
RELEASE_URL="${SAVEADISH_RELEASE_URL:-https://github.com/${REPO}/releases/download/main}"

log() {
  printf '%s\n' "$*"
}

run_systemctl() {
  if [[ "$(id -u)" -eq 0 ]]; then
    systemctl "$@"
  else
    sudo systemctl "$@"
  fi
}

file_sha256() {
  if command -v sha256sum >/dev/null 2>&1 && sha256sum --version 2>/dev/null | grep -q GNU; then
    sha256sum "$1" | awk '{print $1}'
  else
    shasum -a 256 "$1" | awk '{print $1}'
  fi
}

verify_listed_file() {
  local sums="$1"
  local file="$2"
  local expected actual
  expected="$(awk -v name="$file" '$2 == name { print $1; exit }' "$sums")"
  if [[ -z "$expected" ]]; then
    log "SHA256SUMS does not list ${file}."
    return 1
  fi
  actual="$(file_sha256 "$file")"
  if [[ "$actual" != "$expected" ]]; then
    log "Checksum mismatch for ${file}."
    return 1
  fi
}

if [[ "$AUTO_UPDATE" != "1" ]]; then
  log "Auto-update is off."
  exit 0
fi

if [[ -n "$PIN_COMMIT" ]]; then
  log "This server is pinned, so auto-update is skipped."
  exit 0
fi

arch="$(uname -m)"
case "$arch" in
  x86_64) asset="saveadish-linux-x86_64.tar.gz" ;;
  aarch64 | arm64) asset="saveadish-linux-aarch64.tar.gz" ;;
  *)
    log "No Saveadish build is published for ${arch}."
    exit 1
    ;;
esac

mkdir -p "$STATE_DIR"
if command -v flock >/dev/null 2>&1; then
  exec 9>"$STATE_DIR/update.lock"
  if ! flock -n 9; then
    log "Another Saveadish update is already running."
    exit 0
  fi
fi

installed=""
if [[ -f "$STATE_DIR/installed-commit" ]]; then
  installed="$(tr -d '[:space:]' < "$STATE_DIR/installed-commit")"
fi

work="$(mktemp -d)"
cleanup() {
  rm -rf "$work"
}
trap cleanup EXIT

if ! curl -fsSL --retry 3 --retry-delay 2 "$RELEASE_URL/COMMIT" -o "$work/COMMIT"; then
  log "GitHub has no Saveadish main release yet, or GitHub cannot be reached. Leaving the running server alone."
  exit 0
fi
remote="$(tr -d '[:space:]' < "$work/COMMIT")"
if [[ -z "$remote" ]]; then
  log "The GitHub main release did not name a commit. Leaving the running server alone."
  exit 0
fi
if [[ -n "$installed" && "$installed" == "$remote" ]]; then
  log "Already on ${remote}."
  exit 0
fi

if ! curl -fsSL --retry 3 --retry-delay 2 "$RELEASE_URL/$asset" -o "$work/$asset"; then
  log "Could not download ${asset}. Leaving the running server alone."
  exit 0
fi
if ! curl -fsSL --retry 3 --retry-delay 2 "$RELEASE_URL/SHA256SUMS" -o "$work/SHA256SUMS"; then
  log "Could not download SHA256SUMS. Leaving the running server alone."
  exit 0
fi

(
  cd "$work"
  verify_listed_file SHA256SUMS "$asset"
  if awk '$2 == "COMMIT" { found=1 } END { exit !found }' SHA256SUMS; then
    verify_listed_file SHA256SUMS COMMIT
  fi
)

mkdir -p "$work/unpack"
tar -C "$work/unpack" -xzf "$work/$asset"
test -x "$work/unpack/saveadish-server"
test -f "$work/unpack/web/index.html"
grep -q 'saveadish-ui' "$work/unpack/web/index.html"

previous_bin="${BIN}.previous"
previous_web="${WEB_DIR}.previous"
rm -rf "$previous_web"
if [[ -e "$BIN" ]]; then
  cp -a "$BIN" "$previous_bin"
fi
if [[ -d "$WEB_DIR" ]]; then
  cp -a "$WEB_DIR" "$previous_web"
fi

rollback() {
  log "Update failed. Restoring the previous build."
  if [[ -e "$previous_bin" ]]; then
    cp -a "$previous_bin" "$BIN"
  fi
  if [[ -d "$previous_web" ]]; then
    rm -rf "$WEB_DIR"
    cp -a "$previous_web" "$WEB_DIR"
  fi
  if command -v systemctl >/dev/null 2>&1; then
    run_systemctl restart "$SERVICE" || true
  fi
}

service_user=""
if command -v systemctl >/dev/null 2>&1; then
  service_user="$(run_systemctl show -p User --value "$SERVICE" 2>/dev/null || true)"
fi

mkdir -p "$(dirname "$BIN")" "$WEB_DIR"
install -m 755 "$work/unpack/saveadish-server" "$BIN"
rm -rf "${WEB_DIR}.new"
mkdir -p "${WEB_DIR}.new"
cp -a "$work/unpack/web/." "${WEB_DIR}.new/"
rm -rf "$WEB_DIR"
mv "${WEB_DIR}.new" "$WEB_DIR"

if [[ -n "$service_user" && "$service_user" != "root" ]]; then
  chown "$service_user:$service_user" "$BIN" || true
  chown -R "$service_user:$service_user" "$WEB_DIR" || true
fi

if command -v systemctl >/dev/null 2>&1; then
  if ! run_systemctl restart "$SERVICE"; then
    rollback
    exit 1
  fi
fi

ok=0
for _ in $(seq 1 40); do
  if curl -fsS "$HEALTH_URL" | grep -Eq '"ok"[[:space:]]*:[[:space:]]*true'; then
    ok=1
    break
  fi
  sleep 0.5
done
if [[ "$ok" != "1" ]]; then
  rollback
  exit 1
fi

homepage="$(curl -fsS "$HOME_URL" || true)"
if [[ "$homepage" != *saveadish-ui* ]] || [[ "$homepage" == *"web app files are not installed"* ]]; then
  rollback
  exit 1
fi

printf '%s\n' "$remote" > "$STATE_DIR/installed-commit"
log "Updated to ${remote}."
