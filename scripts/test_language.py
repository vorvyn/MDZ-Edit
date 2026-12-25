"""Run after cargo build -p mdpack-app --features driver on Windows."""
import ctypes
import json
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
TARGET = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))


def run(data, commands, *paths):
    env = dict(os.environ, MDPACK_DATA_DIR=str(data), GPUI_KIT_DRIVER="stdin",
               GPUI_KIT_DRIVER_SIZE="870x620")
    proc = subprocess.run(
        [TARGET / "debug" / "mdzedit.exe", *paths], env=env,
        input="\n".join(["wait 400", *commands, ""]).encode("utf8"),
        capture_output=True, timeout=30, creationflags=subprocess.CREATE_NO_WINDOW,
    )
    replies = [json.loads(line) for line in proc.stdout.splitlines()]
    failures = [reply for reply in replies if not reply.get("ok")]
    if proc.returncode or failures or len(replies) != len(commands) + 1:
        raise RuntimeError(f"Driver failed: {failures}, {proc.stderr.decode(errors='replace')}")
    return [[e["label"] for e in reply["elements"] if e["visible"]]
            for reply in replies if "elements" in reply]


def test_language():
    display = ctypes.windll.kernel32.GetUserDefaultUILanguage()
    auto = "语言" if display in (0x0004, 0x0804, 0x1004) else "Language"
    with tempfile.TemporaryDirectory(dir=TARGET) as temp:
        data = Path(temp)
        settings = data / "settings.json"
        settings.write_text('{"theme":"dark","autosave_enabled":false}', encoding="utf8")

        first = run(data, [
            "find id:language-menu", "click id:language-menu", "find role:menuitem",
            "click label:English", "find id:welcome-new", "key f1", "find id:about-close",
        ])
        assert first[0] == [auto], first
        assert set(first[1]) == {"跟随系统" if auto == "语言" else "System Default", "简体中文", "English"}, first
        assert first[2:] == [["New Document"], ["Close"]], first
        assert json.loads(settings.read_text(encoding="utf8"))["language"] == "en"

        document = data / "语言 测试.txt"
        document.write_bytes("Original 中文\r\n".encode("utf8"))
        second = run(data, [
            "find id:language-menu", "key ctrl-end", "type edited", "key ctrl-f",
            "type Original", "find id:replace-all", "click id:language-menu",
            "click label:简体中文", "find id:replace-all", "click id:find-close",
            "key ctrl-s", "wait 650",
        ], document)
        assert second == [["Language"], ["Replace All"], ["全部替换"]], second
        assert document.read_bytes() == "Original 中文\r\nedited".encode("utf8")
        assert json.loads(settings.read_text(encoding="utf8"))["language"] == "zh-CN"

        # Closing Find must restore the shortcuts used in the bilingual reading guide.
        guide = data / "Guide.md"
        guide.write_text("# North shore\n\nField notes\n", encoding="utf8")
        outline = run(data, [
            "find id:outline-item-0", "key ctrl-f", "type shore", "click id:find-close",
            "key ctrl-shift-m", "find id:outline-item-0",
        ], guide)
        assert outline == [["North shore"], []], outline

        third = run(data, [
            "find id:language-menu", "click id:language-menu", "click label:跟随系统",
            "find id:language-menu",
        ])
        assert third == [["语言"], [auto]], third
        saved = json.loads(settings.read_text(encoding="utf8"))
        assert saved["language"] == "system" and saved["theme"] == "dark"
        assert saved["autosave_enabled"] is False
        assert run(data, ["find id:language-menu"]) == [[auto]]
        print(f"Language switching, persistence and unsaved text passed (Windows UI 0x{display:04x}).")


if __name__ == "__main__":
    test_language()
