#!/usr/bin/env python3
"""Rebuild and redeploy the Rust Saveadish server when source files change."""

from __future__ import annotations

import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REMOTE = "ubuntu@10.0.0.69"
REMOTE_ROOT = "/opt/family-recipes"
WATCH = [
    ROOT / "Cargo.toml",
    ROOT / "crates",
]
SKIP_PARTS = {"target", ".git"}
POLL_SECONDS = 1.5


def snapshot() -> dict[str, float]:
    found: dict[str, float] = {}
    for item in WATCH:
        paths = [item] if item.is_file() else list(item.rglob("*")) if item.exists() else []
        for path in paths:
            if not path.is_file():
                continue
            if any(part in SKIP_PARTS for part in path.parts):
                continue
            found[str(path)] = path.stat().st_mtime
    return found


def run(command: list[str]) -> None:
    subprocess.run(command, check=True)


def deploy() -> None:
    dist_index = ROOT / "crates" / "saveadish-ui" / "dist" / "index.html"
    if not dist_index.is_file():
        raise RuntimeError("Saveadish web build is missing; leaving the live site unchanged.")
    run(
        [
            "rsync",
            "-az",
            "--delete",
            "--exclude",
            "target",
            f"{ROOT}/",
            f"{REMOTE}:{REMOTE_ROOT}/saveadish/",
        ]
    )
    run(
        [
            "ssh",
            "-o",
            "BatchMode=yes",
            REMOTE,
            "bash",
            f"{REMOTE_ROOT}/saveadish/scripts/remote-deploy.sh",
        ]
    )
    last_error = ""
    for _ in range(40):
        health = subprocess.run(
            ["ssh", "-o", "BatchMode=yes", REMOTE, "curl", "-fsS", "http://127.0.0.1:8000/api/health"],
            capture_output=True,
            text=True,
        )
        if health.returncode == 0:
            print(health.stdout.strip(), flush=True)
            return
        last_error = (health.stderr or health.stdout or f"exit {health.returncode}").strip()
        time.sleep(0.5)
    raise RuntimeError(f"Saveadish did not come back after deploy: {last_error}")


def main() -> int:
    print("Watching Rust Saveadish files. Edits rebuild and redeploy the live server.", flush=True)
    previous = snapshot()
    deploy()
    while True:
        time.sleep(POLL_SECONDS)
        current = snapshot()
        if current == previous:
            continue
        changed = [path for path, mtime in current.items() if previous.get(path) != mtime]
        changed += [path for path in previous if path not in current]
        print(f"Change detected ({len(changed)} files). Deploying…", flush=True)
        try:
            deploy()
        except (subprocess.CalledProcessError, RuntimeError) as exc:
            print(f"Deploy failed: {exc}", flush=True)
        previous = snapshot()


if __name__ == "__main__":
    sys.exit(main())
