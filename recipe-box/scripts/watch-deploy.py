#!/usr/bin/env python3
"""Redeploy the recipe server whenever local code changes."""

from __future__ import annotations

import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SERVER = ROOT / "server"
REMOTE = "ubuntu@10.0.0.69"
REMOTE_ROOT = "/opt/family-recipes"
WATCH = [
    SERVER / "app",
    SERVER / "web",
]
SKIP_PARTS = {"__pycache__", ".pytest_cache"}
POLL_SECONDS = 1.0


def snapshot() -> dict[str, float]:
    found: dict[str, float] = {}
    for folder in WATCH:
        if not folder.exists():
            continue
        for path in folder.rglob("*"):
            if not path.is_file():
                continue
            if any(part in SKIP_PARTS for part in path.parts):
                continue
            found[str(path)] = path.stat().st_mtime
    return found


def deploy(python_changed: bool) -> None:
    subprocess.run(
        [
            "rsync",
            "-az",
            "--delete",
            "--exclude",
            "__pycache__",
            "--exclude",
            ".pytest_cache",
            f"{SERVER}/",
            f"{REMOTE}:{REMOTE_ROOT}/server/",
        ],
        check=True,
    )
    if python_changed:
        subprocess.run(
            ["ssh", "-o", "BatchMode=yes", REMOTE, "sudo", "systemctl", "restart", "family-recipes"],
            check=True,
        )
    last_error = ""
    for _ in range(20):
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
    print("Watching recipe server files. Edits redeploy to the live Saveadish server.", flush=True)
    previous = snapshot()
    deploy(python_changed=True)
    while True:
        time.sleep(POLL_SECONDS)
        current = snapshot()
        if current == previous:
            continue
        changed = [path for path, mtime in current.items() if previous.get(path) != mtime]
        changed += [path for path in previous if path not in current]
        python_changed = any(path.endswith(".py") for path in changed)
        print(f"Change detected ({len(changed)} files). Deploying…", flush=True)
        try:
            deploy(python_changed=python_changed)
        except subprocess.CalledProcessError as exc:
            print(f"Deploy failed: {exc}", flush=True)
        previous = snapshot()


if __name__ == "__main__":
    sys.exit(main())
