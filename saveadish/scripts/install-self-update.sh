#!/usr/bin/env bash
# Add the nightly GitHub updater to a server that is already running Saveadish.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CONFIG="${SAVEADISH_UPDATE_CONFIG:-/etc/saveadish/update.env}"

if [[ "$(id -u)" -eq 0 ]]; then
  SUDO=""
else
  SUDO="sudo"
fi

$SUDO mkdir -p /opt/saveadish/scripts /etc/saveadish
$SUDO install -m 755 "$ROOT/scripts/self-update.sh" /opt/saveadish/scripts/self-update.sh
$SUDO cp "$ROOT/deploy/saveadish-update.service" /etc/systemd/system/saveadish-update.service
$SUDO cp "$ROOT/deploy/saveadish-update.timer" /etc/systemd/system/saveadish-update.timer

if [[ ! -f "$CONFIG" ]]; then
  echo "Write ${CONFIG} before enabling the timer." >&2
  exit 1
fi

$SUDO systemctl daemon-reload
$SUDO systemctl enable --now saveadish-update.timer
echo "Nightly Saveadish updates are on."
