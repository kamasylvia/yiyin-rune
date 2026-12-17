#!/usr/bin/env python3
"""``lut-probe`` 第二步的取数辅助：列出每张图层里不透明像素的颜色（看色彩管理有没有改动填充色），
并对指定颜色把「原始值 → 黄金值」的映射与 256 个源色档的表逐张比，打印偏差为 0 的源色档。

用法（仓库根目录，先跑探针）::

    uv run --with pyobjc-framework-Cocoa --with pyobjc-framework-Quartz --with pyobjc-framework-CoreText \\
        --with uharfbuzz --with fonttools --with numpy --with skia-python --with pillow python3 \\
        .work/rust-migration/probes/lut-probe/colors.py
"""

from __future__ import annotations

import json
import sys
from collections import Counter
from pathlib import Path

import numpy as np
from PIL import Image

PROBE = Path(__file__).resolve().parent
OUT = PROBE / "out"


def main() -> int:
    only = set(sys.argv[1:])
    rows = []
    for png in sorted(OUT.glob("*.png")):
        color = "#" + png.stem
        if only and color not in only:
            continue
        rgba = np.asarray(Image.open(png).convert("RGBA"))
        opaque = rgba[rgba[..., 3] == 255]
        counter = Counter(map(tuple, opaque[..., :3].tolist()))
        top = counter.most_common(2)
        rows.append((color, int((rgba[..., 3] == 255).sum()), top))
    for color, count, top in rows:
        shown = ", ".join(f"rgb{tuple_}×{n}" for tuple_, n in top)
        print(f"{color}  不透明像素 {count:6d}  颜色: {shown}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
