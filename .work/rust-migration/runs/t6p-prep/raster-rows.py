#!/usr/bin/env python3
"""看一层里黄金与无 hinting 路径填充的逐行、逐格 alpha，判断差距来自纵向处理还是色调。

每格依次打印「黄金 / 无 hinting 的线性覆盖率 / 按 CoreGraphics 公式换算后的值」，行末是整行墨量。

用法（仓库根目录）::

    uv run --with uharfbuzz --with fonttools --with numpy --with skia-python --with pillow python3 \\
        .work/rust-migration/runs/t6p-prep/raster-rows.py <用例> <夹具> <图层序号> [--rows 20-30] [--cols 28-64]
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

MIGRATION = Path(__file__).resolve().parents[2]


def load(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def parse_range(text: str) -> tuple[int, int]:
    start, end = text.split("-")
    return int(start), int(end)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("case")
    parser.add_argument("fixture")
    parser.add_argument("index", type=int)
    parser.add_argument("--rows", default="0-13")
    parser.add_argument("--cols", default="0-60")
    args = parser.parse_args()
    fit = load("text_raster_fit", MIGRATION / "tools/text-raster-fit.py")
    gap = load("raster_gap", Path(__file__).resolve().parent / "raster-gap.py")
    reference = fit.load_reference()
    model = reference.Model("skia", "skia")
    dump = MIGRATION / "golden-meta" / args.case / "dump" / args.fixture
    layer = json.loads((dump / "geometry.json").read_text(encoding="utf-8"))["texts"][args.index]
    golden = np.asarray(Image.open(MIGRATION / "golden" / args.case / "dump" / args.fixture / f"text_{args.index}.png").convert("RGBA"))[..., 3]
    linear = fit.render(reference, model, layer, layer["w"], golden.shape[0], {"round_y": True})[..., 3]
    ours = gap.tone(linear)
    print("图层", layer["w"], "x", golden.shape[0], "| 段：", [(s["value"][:12], s["font"][:26], s["x"], s["y"]) for s in layer["segments"]])
    r0, r1 = parse_range(args.rows)
    c0, c1 = parse_range(args.cols)
    print(f"行 {r0}–{r1}，列 {c0}–{c1}。每格三个数：黄金 / 线性覆盖率 / 换算后")
    print("     列  " + " ".join(f"{c:>11d}" for c in range(c0, c1 + 1)))
    for r in range(r0, min(r1 + 1, golden.shape[0])):
        cells = " ".join(f"{g:3d}/{l:3d}/{o:3d}" for g, l, o in zip(golden[r, c0:c1 + 1], linear[r, c0:c1 + 1], ours[r, c0:c1 + 1]))
        print(f"{r:4d}     {cells}   行墨量 {int(golden[r].sum()):7d} / {int(linear[r].sum()):7d} / {int(ours[r].sum()):7d}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
