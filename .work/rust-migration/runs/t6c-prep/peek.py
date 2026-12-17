#!/usr/bin/env python3
"""打印 ``diff-mark.py`` 标出的像素团附近的小块（黄金与 ours 并排），看差别是「挪了一个像素」还是「取值不同」。

用法（仓库根目录）::

    uv run --with numpy --with pillow python3 .work/rust-migration/runs/t6c-prep/peek.py <目录> y,x [y,x ...]
"""

from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
from PIL import Image


def main() -> int:
    folder = Path(sys.argv[1])
    golden = np.asarray(Image.open(folder / "golden.png").convert("RGBA"))[..., 3].astype(np.int32)
    ours = np.asarray(Image.open(folder / "ours.png").convert("RGBA"))[..., 3].astype(np.int32)
    for spec in sys.argv[2:]:
        y, x = (int(v) for v in spec.split(","))
        y0, y1, x0, x1 = max(0, y - 3), y + 4, max(0, x - 5), x + 6
        print(f"== 行 {y0}–{y1 - 1}，列 {x0}–{x1 - 1}（左：黄金；右：ours）")
        for r in range(y0, y1):
            print("  " + " ".join(f"{golden[r, c]:3d}" for c in range(x0, x1)) + "   |  " + " ".join(f"{ours[r, c]:3d}" for c in range(x0, x1)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
