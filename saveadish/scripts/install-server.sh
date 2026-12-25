#!/usr/bin/env bash
# Install a published Saveadish main build and turn on nightly updates.
set -euo pipefail

REPO="${SAVEADISH_GITHUB_REPO:-BadBraddA1/saveadish}"
ROOT="${SAVEADISH_ROOT:-/opt/saveadish}"
SERVICE_USER="${SAVEADISH_USER:-saveadish}"
RELEASE_URL="https://github.com/${REPO}/releases/download/main"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
REPO_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"

if [[ "$(id -u)" -eq 0 ]]; then
  SUDO=""
else
  SUDO="sudo"
fi

if ! command -v systemctl >/dev/null 2>&1; then
  echo "This install script needs systemd." >&2
  exit 1
fi

arch="$(uname -m)"
case "$arch" in
  x86_64) asset="saveadish-linux-x86_64.tar.gz" ;;
  aarch64 | arm64) asset="saveadish-linux-aarch64.tar.gz" ;;
  *)
    echo "No Saveadish build is published for ${arch}." >&2
    exit 1
    ;;
esac

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
curl -fsSL "$RELEASE_URL/$asset" -o "$work/$asset"
curl -fsSL "$RELEASE_URL/SHA256SUMS" -o "$work/SHA256SUMS"
curl -fsSL "$RELEASE_URL/COMMIT" -o "$work/COMMIT"
(
  cd "$work"
  expected="$(awk -v name="$asset" '$2 == name { print $1; exit }' SHA256SUMS)"
  if [[ -z "$expected" ]]; then
    echo "SHA256SUMS does not list ${asset}." >&2
    exit 1
  fi
  actual="$(sha256sum "$asset" | awk '{print $1}')"
  if [[ "$actual" != "$expected" ]]; then
    echo "Checksum mismatch for ${asset}." >&2
    exit 1
  fi
  if awk '$2 == "COMMIT" { found=1 } END { exit !found }' SHA256SUMS; then
    expected="$(awk '$2 == "COMMIT" { print $1; exit }' SHA256SUMS)"
    actual="$(sha256sum COMMIT | awk '{print $1}')"
    if [[ "$actual" != "$expected" ]]; then
      echo "Checksum mismatch for COMMIT." >&2
      exit 1
    fi
  fi
)
mkdir -p "$work/unpack"
tar -C "$work/unpack" -xzf "$work/$asset"
test -x "$work/unpack/saveadish-server"
test -f "$work/unpack/web/index.html"
grep -q 'saveadish-ui' "$work/unpack/web/index.html"

if ! id "$SERVICE_USER" >/dev/null 2>&1; then
  $SUDO useradd --system --home "$ROOT" --shell /usr/sbin/nologin "$SERVICE_USER"
fi

$SUDO mkdir -p "$ROOT/bin" "$ROOT/web" "$ROOT/data" "$ROOT/scripts" "$ROOT/update-state" /etc/saveadish /etc/systemd/system
$SUDO install -m 755 "$work/unpack/saveadish-server" "$ROOT/bin/saveadish-server"
$SUDO rm -rf "$ROOT/web"
$SUDO mkdir -p "$ROOT/web"
$SUDO cp -a "$work/unpack/web/." "$ROOT/web/"
$SUDO install -m 755 "$SCRIPT_DIR/self-update.sh" "$ROOT/scripts/self-update.sh"

$SUDO tee /etc/systemd/system/saveadish.service >/dev/null <<EOF
[Unit]
Description=Saveadish recipe server
After=network.target

[Service]
Type=simple
User=${SERVICE_USER}
WorkingDirectory=${ROOT}
Environment=DATA_DIR=${ROOT}/data
Environment=WEB_DIR=${ROOT}/web
Environment=PORT=8000
ExecStart=${ROOT}/bin/saveadish-server
Restart=on-failure
RestartSec=2

[Install]
WantedBy=multi-user.target
EOF

$SUDO cp "$REPO_DIR/deploy/saveadish-update.service" /etc/systemd/system/saveadish-update.service
$SUDO cp "$REPO_DIR/deploy/saveadish-update.timer" /etc/systemd/system/saveadish-update.timer

if [[ ! -f /etc/saveadish/update.env ]]; then
  $SUDO tee /etc/saveadish/update.env >/dev/null <<EOF
SAVEADISH_AUTO_UPDATE=1
SAVEADISH_PIN_COMMIT=
SAVEADISH_GITHUB_REPO=${REPO}
SAVEADISH_BIN=${ROOT}/bin/saveadish-server
SAVEADISH_WEB_DIR=${ROOT}/web
SAVEADISH_STATE_DIR=${ROOT}/update-state
SAVEADISH_SERVICE=saveadish
SAVEADISH_HEALTH_URL=http://127.0.0.1:8000/api/health
SAVEADISH_HOME_URL=http://127.0.0.1:8000/
EOF
fi

commit="$(tr -d '[:space:]' < "$work/COMMIT")"
printf '%s\n' "$commit" | $SUDO tee "$ROOT/update-state/installed-commit" >/dev/null
$SUDO chown -R "$SERVICE_USER:$SERVICE_USER" "$ROOT"
$SUDO chmod 755 "$ROOT/scripts/self-update.sh" "$ROOT/bin/saveadish-server"
$SUDO systemctl daemon-reload
$SUDO systemctl enable --now saveadish
$SUDO systemctl enable --now saveadish-update.timer
echo "Saveadish is installed. Open http://127.0.0.1:8000 and create the admin account."
echo "Nightly updates from GitHub main are on. Set SAVEADISH_AUTO_UPDATE=0 in /etc/saveadish/update.env to turn them off."
