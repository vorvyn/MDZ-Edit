"""Check content-sized tables and document zoom in the Windows driver build."""
import json
from pathlib import Path
import tempfile

from ui_driver import TARGET, run_driver


def zoom(ticks, x=510):
    # The driver carries modifiers from pointer down to pointer up.
    wheel = f"scroll {x} 260 0 {3 if ticks > 0 else -3} line"
    return [f"down {x} 260 middle mods=ctrl", *([wheel] * abs(ticks)),
            f"up {x} 260 middle", "wait 120"]


def test_editor():
    with tempfile.TemporaryDirectory(dir=TARGET) as temp:
        data = Path(temp)
        settings = data / "settings.json"
        settings.write_text('{"autosave_enabled":false,"auto_check_updates":false}', encoding="utf8")
        path = data / "example.md"
        content = ("## 专长\n\n| 等级 | 专长 |\n| ---: | :--- |\n"
                   "| 1 | Maximize Spell（最大化法术） |\n"
                   "| 22（天命） | Epic Spell Power: Electricity（史诗法术强度：电击） |\n\n"
                   + "Next paragraph\n\n" * 24).encode("utf8")
        path.write_bytes(content)

        cols = "find role:columnheader"
        table = "find role:table"
        initial, wide, sidebar, smaller, scrolled = run_driver(data, [
            cols, table, *zoom(2, x=100), cols, *zoom(-3), cols,
            "scroll 510 260 0 -3 line", "wait 450", cols,
        ], path, size="1180x720")
        first, second = [e["bounds"] for e in initial]
        assert first["width"] * 2 < second["width"], initial
        assert abs(first["x"] + first["width"] - second["x"]) < 1
        assert sidebar == initial
        assert smaller[0]["bounds"]["width"] < first["width"]
        assert scrolled[0]["bounds"]["y"] < smaller[0]["bounds"]["y"]
        assert json.loads(settings.read_text(encoding="utf8"))["font_size"] == 14

        restored, reset, narrow = run_driver(data, [
            cols, "key ctrl-0", "wait 120", cols, table,
            "key ctrl-shift-m", *zoom(1), "wait 450",
        ], path, size="720x620")
        assert restored[0]["bounds"]["width"] == smaller[0]["bounds"]["width"]
        assert reset[0]["bounds"]["width"] == first["width"]
        assert narrow[0]["bounds"]["height"] > wide[0]["bounds"]["height"]
        assert json.loads(settings.read_text(encoding="utf8"))["font_size"] == 18
        assert path.read_bytes() == content

        text = data / "literal.txt"
        text.write_bytes(content)
        for ticks, limit in [(-8, 12), (22, 32)]:
            run_driver(data, [*zoom(ticks), "wait 450"], text)
            assert json.loads(settings.read_text(encoding="utf8"))["font_size"] == limit
        assert text.read_bytes() == content
        print("Table layout, wheel scrolling, zoom, reset and persistence passed.")


if __name__ == "__main__":
    test_editor()
