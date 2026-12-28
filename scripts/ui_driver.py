"""Run the Windows driver build in an isolated profile and return visible query results."""
import json
import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
TARGET = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))


def run_driver(data, commands, *paths, size="870x620"):
    env = dict(os.environ, MDPACK_DATA_DIR=str(data), GPUI_KIT_DRIVER="stdin",
               GPUI_KIT_DRIVER_SIZE=size)
    proc = subprocess.run(
        [TARGET / "debug" / "mdzedit.exe", *paths], env=env,
        input="\n".join(["wait 400", *commands, ""]).encode("utf8"),
        capture_output=True, timeout=30, creationflags=subprocess.CREATE_NO_WINDOW,
    )
    replies = [json.loads(line) for line in proc.stdout.splitlines()]
    failures = [reply for reply in replies if not reply.get("ok")]
    if proc.returncode or failures or len(replies) != len(commands) + 1:
        raise RuntimeError(f"Driver failed: {failures}, {proc.stderr.decode(errors='replace')}")
    return [[e for e in reply["elements"] if e["visible"]]
            for reply in replies if "elements" in reply]
