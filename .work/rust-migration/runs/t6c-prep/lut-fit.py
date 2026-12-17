#!/usr/bin/env python3
"""把 CoreGraphics 探针（画法 A）的 alpha 与黄金的 alpha 对成经验查表：同一个探针值对应哪些黄金值。

如果是干净的查表关系（同一个输入只对应一个输出），说明 Skia 只是多做了一步线性或分段线性的对比度变换，
就能把那条公式拟出来。用法（仓库根目录）::

    uv run --with pillow --with numpy python3 lut-fit.py <探针 alpha PNG> <黄金 PNG>
"""

from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
from PIL import Image


def main() -> int:
    ours = np.asarray(Image.open(sys.argv[1]).convert("RGBA"))[..., 3]
    golden = np.asarray(Image.open(sys.argv[2]).convert("RGBA"))[..., 3]
    rows = []
    for value in range(256):
        selected = golden[ours == value]
        if selected.size == 0:
            rows.append((value, 0, None, None, None))
            continue
        values, counts = np.unique(selected, return_counts=True)
        rows.append((value, int(selected.size), int(values[counts.argmax()]), int(values.min()), int(values.max())))
    print("探针值  像素数  黄金众数  最小  最大")
    for row in rows:
        if row[1]:
            print(f"{row[0]:7d} {row[1]:7d} {row[2]:9d} {row[3]:5d} {row[4]:5d}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
