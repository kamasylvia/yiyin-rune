#!/usr/bin/env python3
"""把 ``layer-look.py`` 存下的 ``golden.png`` 与 ``ours.png`` 逐像素比，标出差的位置并存成 ``diff.png``，
再列出差比较大的像素团（按连通行列粗分）的位置和取值，方便定因。

用法（仓库根目录）::

    uv run --with numpy --with pillow python3 .work/rust-migration/runs/t6c-prep/diff-mark.py <目录>
"""

from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
from PIL import Image

BIG = 16


def main() -> int:
    folder = Path(sys.argv[1])
    golden = np.asarray(Image.open(folder / "golden.png").convert("RGBA"))[..., 3].astype(np.int32)
    ours = np.asarray(Image.open(folder / "ours.png").convert("RGBA"))[..., 3].astype(np.int32)
    diff = ours - golden
    big = np.abs(diff) > BIG
    rows, cols = np.nonzero(big)
    print(f"尺寸 {golden.shape[1]} × {golden.shape[0]}；有差的像素 {(diff != 0).sum()}，差超过 {BIG} 的 {big.sum()}；"
          f"最大差 {np.abs(diff).max()}，平均绝对差 {np.abs(diff).mean():.5f}")
    # 按 8×8 的块聚成团。
    blocks: dict[tuple[int, int], list[tuple[int, int]]] = {}
    for y, x in zip(rows, cols):
        blocks.setdefault((y.item() // 8, x.item() // 8), []).append((y.item(), x.item()))
    for (by, bx), pixels in sorted(blocks.items(), key=lambda item: -len(item[1]))[:14]:
        ys = [p[0] for p in pixels]
        xs = [p[1] for p in pixels]
        values = ", ".join(f"({y},{x}) {golden[y, x]}→{ours[y, x]}" for y, x in sorted(pixels, key=lambda p: -abs(diff[p]))[:4])
        print(f"  团 行 {min(ys)}–{max(ys)} 列 {min(xs)}–{max(xs)}（块 {by},{bx}）{len(pixels)} 像素：{values}")
    marked = np.dstack([golden, golden, golden] + [np.full_like(golden, 255)])
    marked[diff != 0] = (255, 200, 0, 255)
    marked[big] = (255, 0, 0, 255)
    Image.fromarray(marked.astype(np.uint8), "RGBA").save(folder / "diff.png")
    print(f"标好的图存到 {folder / 'diff.png'}（黄：有差；红：差超过 {BIG}）")
    return 0


if __name__ == "__main__":
    sys.exit(main())
