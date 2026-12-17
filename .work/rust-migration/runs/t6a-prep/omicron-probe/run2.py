#!/usr/bin/env python3
"""给系统回退的字形补一批探针（第二步）：把所有覆盖 ``ό`` 的系统字族逐个写进字体串，在 Chromium 112 里量，
看哪一个的五个量与「缺字回退」的实测逐位相同；同时把回退的 ``ό`` 画成 PNG，留着直接看字形。

第一步（``run.py``）已经确认：直接写 ``Helvetica`` 时 Chromium 给的 ``ό`` 与 Rust 读出的 Helvetica-Bold 字形逐位相同，
但缺字回退时 Chromium 用的是另一个字形（宽 0.60 em、墨迹右沿 0.959 em、上沿 0.722 em）。

用法（仓库根目录）::

    uv run --with uharfbuzz --with fonttools python3 .work/rust-migration/runs/t6a-prep/omicron-probe/run2.py [--rerun]
"""

from __future__ import annotations

import glob
import json
import os
import subprocess
import sys
from pathlib import Path

import uharfbuzz as hb

HERE = Path(__file__).resolve().parent
MIGRATION = HERE.parents[2]
REPO = MIGRATION.parents[1]
FIELDS = ("width", "left", "right", "ascent", "descent")
CHAR = "ό"
ROOTS = ["/System/Library/Fonts", "/System/Library/AssetsV2", "/Library/Fonts"]
# yiyin 的字体串（族列表以 PingFang SC 结尾，缺的字以它为基准去问系统）。
FALLBACK_FONTS = [
    "bold 100.02px PingFang SC, PingFang SC",
    "100.02px PingFang SC, PingFang SC",
    "italic 100.02px PingFang SC, PingFang SC",
    "bold italic 100.02px PingFang SC, PingFang SC",
    "italic 18.018px PingFang SC, PingFang SC",
]
RENDERS = [
    {"font": "bold 100.02px PingFang SC, PingFang SC", "text": "κόσμε", "png": "render-bold-fallback.png", "size": [330, 100, 3], "origin": [10, 90]},
    {"font": "bold 100.02px Helvetica, PingFang SC", "text": "κόσμε", "png": "render-bold-helvetica.png", "size": [330, 100, 3], "origin": [10, 90]},
    {"font": "bold 100.02px PingFang SC, PingFang SC", "text": "ό", "png": "render-omicron-fallback.png", "size": [130, 100, 4], "origin": [10, 90]},
    {"font": "bold 100.02px Helvetica, PingFang SC", "text": "ό", "png": "render-omicron-helvetica.png", "size": [130, 100, 4], "origin": [10, 90]},
    {"font": "bold 100.02px \"Gill Sans\", PingFang SC", "text": "ό", "png": "render-omicron-gillsans.png", "size": [130, 100, 4], "origin": [10, 90]},
    {"font": "italic 100.02px PingFang SC, PingFang SC", "text": "ό κόσμε", "png": "render-italic-fallback.png", "size": [420, 110, 3], "origin": [10, 95]},
]


def face_count(data: bytes) -> int:
    if data[:4] == b"ttcf" and len(data) >= 12:
        return int.from_bytes(data[8:12], "big")
    return 1


def families() -> list[str]:
    """覆盖 CHAR 的系统字族的 CSS 族名（优先用 name 表第 16 号，其次第 1 号）。"""
    found: dict[str, None] = {}
    for root in ROOTS:
        for pattern in ("*.ttf", "*.ttc", "*.otf", "*.otc"):
            for file in sorted(glob.glob(f"{root}/**/{pattern}", recursive=True)):
                try:
                    blob = hb.Blob.from_file_path(file)
                except Exception:  # noqa: BLE001
                    continue
                data = bytes(blob.data)
                for index in range(face_count(data)):
                    face = hb.Face(blob, index)
                    font = hb.Font(face)
                    try:
                        if not font.get_nominal_glyph(ord(CHAR)):
                            continue
                        name = face.get_name(16) or face.get_name(1)
                    except Exception:  # noqa: BLE001
                        continue
                    if name and name != "PingFang SC":
                        found[name] = None
    return sorted(found)


def main() -> int:
    inputs_path = HERE / "inputs.json"
    golden_path = HERE / "golden.json"
    if "--rerun" not in sys.argv:
        names = [] if "--render-only" in sys.argv else families()
        pairs = [{"font": font, "text": CHAR} for font in FALLBACK_FONTS]
        pairs += [{"font": f"{weight} 100.02px \"{name}\"", "text": CHAR} for name in names for weight in ("", "bold ", "italic ")]
        pairs += RENDERS
        inputs_path.write_text(json.dumps(pairs, ensure_ascii=False, indent=0) + "\n", encoding="utf-8")
        print(f"覆盖 {CHAR!r} 的系统字族 {len(names)} 个")
        environment = dict(os.environ, YIYIN_REPO=str(REPO))
        subprocess.run([str(REPO / "node_modules/.bin/electron"), str(HERE)], cwd=REPO, check=True, env=environment)
        if "--render-only" in sys.argv:
            return 0
    pairs = json.loads(inputs_path.read_text(encoding="utf-8"))
    golden = json.loads(golden_path.read_text(encoding="utf-8"))["out"]
    measured = [(pair, gold) for pair, gold in zip(pairs, golden) if "png" not in pair]
    fallback = {pair["font"]: gold for pair, gold in measured if pair["font"] in FALLBACK_FONTS}
    for font, gold in fallback.items():
        print(f"回退 {font:48s} " + " ".join(f"{field} {gold[field]:.10f}" for field in FIELDS))
    print("== 显式字族里与回退结果五个量逐位相同的")
    for font, gold in fallback.items():
        weight = "bold " if font.startswith("bold ") else "italic " if font.startswith("italic ") else ""
        hits = [pair["font"] for pair, gold2 in measured
                if pair["font"] not in FALLBACK_FONTS and pair["font"].startswith(weight) and gold2 == gold]
        print(f"回退 {font:48s} -> {hits or '没有'}")
    print("== 显式 Helvetica 与 Times New Roman")
    for pair, gold in measured:
        if pair["font"].endswith('"Helvetica"') or "Times New Roman" in pair["font"]:
            print(f"{pair['font']:48s} " + " ".join(f"{field} {gold[field]:.10f}" for field in FIELDS))
    return 0


if __name__ == "__main__":
    sys.exit(main())
