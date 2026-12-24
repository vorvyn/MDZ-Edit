"""Time Windows driver builds from process creation to the first visible editor control."""

import argparse
import asyncio
import json
import os
from pathlib import Path
from shutil import copyfile
from statistics import median
from subprocess import CREATE_NO_WINDOW
from tempfile import TemporaryDirectory
from time import perf_counter
from zipfile import ZipFile, ZIP_DEFLATED

ROOT = Path(__file__).resolve().parents[1]
SAMPLE = ROOT / "samples" / "项目方案.mdz"


async def visible(app, control):
    while True:
        app.stdin.write(f"find id:{control}\n".encode())
        await app.stdin.drain()
        response = await app.stdout.readline()
        if not response:
            raise RuntimeError("Expected a debug executable built with --features driver")
        if any(item["visible"] for item in json.loads(response)["elements"]):
            return
        await asyncio.sleep(.006)


async def measure(exe, case, workspace, data):
    data.mkdir()
    env = dict(os.environ, MDPACK_DATA_DIR=str(data),
               GPUI_KIT_DRIVER="stdin", GPUI_KIT_DRIVER_SIZE="1320x860")
    args = []
    if case == "document":
        args.append(SAMPLE)
    elif case == "large":
        args.append(workspace / "large sample.mdz")
    elif case == "session":
        tabs = [str(workspace / f"{n}.mdz") for n in range(12)]
        (data / "session.json").write_text(json.dumps(dict(tabs=tabs, active=3)), encoding="utf8")

    start = perf_counter()
    app = await asyncio.create_subprocess_exec(
        exe, *args, env=env, stdin=asyncio.subprocess.PIPE, stdout=asyncio.subprocess.PIPE,
        stderr=asyncio.subprocess.DEVNULL, creationflags=CREATE_NO_WINDOW)
    try:
        if case == "forward":
            await asyncio.wait_for(visible(app, "welcome-new"), 15)
            start = perf_counter()
            sender = await asyncio.create_subprocess_exec(
                exe, SAMPLE, env=env, stdin=asyncio.subprocess.DEVNULL, creationflags=CREATE_NO_WINDOW)
            if await asyncio.wait_for(sender.wait(), 10):
                raise RuntimeError("Second launch failed")
        control = "welcome-new" if case == "empty" else "outline-item-0"
        await asyncio.wait_for(visible(app, control), 15)
        elapsed = round((perf_counter() - start) * 1000)
    finally:
        app.stdin.close()
        try:
            await asyncio.wait_for(app.wait(), 8)
        except TimeoutError:
            app.kill()
            await app.wait()
    return elapsed


async def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--before", type=Path, help="Optional baseline driver executable")
    parser.add_argument("--after", type=Path, default=ROOT / "target/debug/mdzedit.exe")
    parser.add_argument("--runs", type=int, default=7)
    args = parser.parse_args()
    executables = [exe.resolve(strict=True) for exe in (args.before, args.after) if exe]
    if args.runs < 1:
        parser.error("--runs must be positive")
    with TemporaryDirectory(prefix="mdz-bench-", dir=ROOT / "target") as tmp:
        workspace = Path(tmp)
        for n in range(12):
            copyfile(SAMPLE, workspace / f"{n}.mdz")
        with ZipFile(workspace / "large sample.mdz", "w", ZIP_DEFLATED, compresslevel=1) as archive:
            archive.writestr("index.md", "# 测速\n\n" + "一个段落，包含 **加粗** 和其他内容。\n\n" * 500
                             + "[附件](assets/test.pdf)\n")
            archive.writestr("assets/test.pdf", b"X" * (16 * 1024 * 1024))
        for case in ("empty", "document", "forward", "session", "large"):
            timings = {exe: [] for exe in executables}
            for n in range(args.runs):
                # Alternate the order to reduce CPU frequency and other time-dependent bias.
                for i, exe in enumerate(executables if n % 2 == 0 else reversed(executables)):
                    t = await measure(exe, case, workspace, workspace / f"{case}-{n}-{i}")
                    timings[exe].append(t)
            for exe, times in timings.items():
                print(case, exe.name, times, "median", median(times), "ms", flush=True)


if __name__ == "__main__":
    asyncio.run(main())
