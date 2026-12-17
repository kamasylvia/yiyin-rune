#!/usr/bin/env python3
"""核对 Chromium 112 给 HarfBuzz 的前进宽度公式。

输入是 ``probes/advance-probe/result.json``（真实运行时里逐字形量出的 16.16 定点宽度），
用字体文件里的 hmtx 原始宽度按候选公式重算，统计每种公式逐位相同的字形数。
哪一种全部对上，哪一种就是浏览器在这条来路上用的公式。

两条来路（Blink ``harfbuzz_face.cc`` 的 ``GetFunctions``）：

- ``trak`` 表在、``sbix`` 表不在（PingFang SC）：HarfBuzz 5.3.1 的子字体向父字体换算，
  ``units × scale / upem`` 按 int64 整除截断。
- 其余字体：Skia（CoreText）的 float32 宽度，再乘 65536 截断成定点。

``scale`` 是 Blink 的 ``SkiaScalarToHarfBuzzPosition(size)``：float32 的字号乘 65536 后截断。

用法（仓库根目录）::

    uv run --with fonttools --with numpy python3 tools/advance-fit.py [--probe 结果文件]
"""

from __future__ import annotations

import argparse
import glob
import json
import math
import sys
from collections import Counter
from pathlib import Path

import numpy as np
from fontTools.ttLib import TTFont, TTCollection

REPO = Path(__file__).resolve().parents[3]
MIGRATION = REPO / ".work/rust-migration"
F32 = np.float32


def system_font(name: str) -> str:
    hits = sorted(glob.glob(f"/System/Library/Fonts/**/{name}", recursive=True))
    hits += sorted(glob.glob(f"/System/Library/AssetsV2/**/AssetData/{name}", recursive=True))
    if not hits:
        raise SystemExit(f"找不到系统字体 {name}")
    return hits[0]


def load_faces() -> dict[tuple[str, bool], tuple]:
    """(字体名, 是否粗体) → (单位每 em, {字符: hmtx 宽度})。PingFang 的粗体按 CSS 字重匹配落到第 11 号字面。"""
    sources = {
        ("Neoneon", False): (str(REPO / "web/assets/font/Neoneon.otf"), 0),
        ("FrederickatheGreat", False): (str(REPO / "web/assets/font/FrederickatheGreat.ttf"), 0),
        ("FrederickatheGreat", True): (str(REPO / "web/assets/font/FrederickatheGreat.ttf"), 0),
        ("PingFang SC", False): (system_font("PingFang.ttc"), 3),
        ("PingFang SC", True): (system_font("PingFang.ttc"), 11),
        ("Menlo", False): (system_font("Menlo.ttc"), 0),
    }
    faces = {}
    for key, (path, index) in sources.items():
        font = TTFont(path, fontNumber=index, lazy=True)
        cmap = font.getBestCmap()
        faces[key] = (font["head"].unitsPerEm, {chr(cp): font["hmtx"][name][0] for cp, name in cmap.items()})
    return faces


def effective_size(text: str) -> float:
    """字体串里的字号怎么变成有效字号：float32 乘 100 后向下取整到两位小数。"""
    return float(math.floor(float(F32(F32(float(text)) * F32(100)))) / 100)


def hb_scale(size: float) -> int:
    return int(F32(F32(size)) * F32(65536))


def formulas(units: int, upem: int, size: float) -> dict[str, int]:
    scale = hb_scale(size)
    size_f32 = float(F32(size))
    skia = {
        "B1 f32(f64(u)*f64(f32size)/upem)": F32(np.float64(units) * np.float64(size_f32) / np.float64(upem)),
        "B2 f32(f64(u)*f64(size)/upem)": F32(np.float64(units) * np.float64(size) / np.float64(upem)),
        "B3 f32(f32(u)*f32size/f32(upem))": F32(F32(units) * F32(size) / F32(upem)),
        "B4 f32(f64(u)*(f64(f32size)/upem))": F32(np.float64(units) * (np.float64(size_f32) / np.float64(upem))),
        "B5 f32(f64(u)/upem*f64(f32size))": F32(np.float64(units) / np.float64(upem) * np.float64(size_f32)),
        "B6 f32(f32(u)*f32size)/f32(upem)": F32(F32(F32(units) * F32(size)) / F32(upem)),
    }
    out = {
        "A  trunc(u*scale/upem)": (units * scale) // upem if units >= 0 else -((-units * scale) // upem),
        "R  round(u*scale/upem)": (units * scale + upem // 2) // upem,
        "H  hb531 两步": (units * ((scale << 16) // upem) + 32768) >> 16,
    }
    for label, value in skia.items():
        # SkiaScalarToHarfBuzzPosition 是 clampTo<int>(v * 65536)，float32 乘法后向零截断。
        fixed = F32(value * F32(65536))
        out[label + " →trunc16.16"] = int(fixed)
        out[label + " →round16.16"] = int(F32(fixed + F32(0.5)))
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--probe", type=Path, default=MIGRATION / "probes/advance-probe/result.json")
    args = ap.parse_args()

    probe = json.loads(args.probe.read_text())
    faces = load_faces()
    score: dict[str, Counter] = {}
    total = Counter()
    misses: dict[str, list] = {}
    for group in probe["out"]:
        key = (group["font"], group["bold"])
        size = effective_size(group["size"])
        upem, advances = faces[key]
        label = f"{key[0]}{' 粗' if key[1] else ''}"
        for ch, glyph in group["glyphs"].items():
            if ch not in advances:
                continue
            total[label] += 1
            for name, value in formulas(advances[ch], upem, size).items():
                stats = score.setdefault(name, Counter())
                stats["all"] += 1
                if value == glyph["pos"]:
                    stats[label] += 1
                elif len(misses.setdefault(name, [])) < 3:
                    misses[name].append(f"{label} {size} {ch!r}: 黄金 {glyph['pos']} 公式 {value}")
    print(f"探针 {probe['chromium'].split(' Chrome/')[1].split(' ')[0]}；每字体字形数：{dict(total)}")
    print(f"{'公式':44s} {'全部':>9s} 逐字体命中")
    for name, stats in sorted(score.items(), key=lambda kv: -sum(v for k, v in kv[1].items() if k != "all")):
        hit = sum(v for k, v in stats.items() if k != "all")
        per = "  ".join(f"{k} {stats[k]}/{total[k]}" for k in total)
        print(f"{name:44s} {hit:4d}/{stats['all']:4d}  {per}")
        if hit != stats["all"]:
            for line in misses.get(name, [])[:2]:
                print(f"    未中例：{line}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
