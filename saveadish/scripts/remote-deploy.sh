#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
cd /opt/family-recipes/saveadish
cargo build --release -p saveadish-server
sudo systemctl restart saveadish
