#!/usr/bin/env python3
"""挑一个图标段细看：打印段的参数、黄金图层在图标列带里的非零范围、resvg 结果的非零范围，
再把两者每行每列的 alpha 总和并排列出来，判断差在落点、尺寸还是描边方式。

用法（仓库根目录）::

    uv run --with resvg-py --with numpy --with pillow python3 .work/rust-migration/runs/t6c-prep/icon-look.py <用例> <夹具> <图层号> [段序号]
"""

from __future__ import annotations

import io
import json
import sys
from pathlib import Path

import numpy as np
import resvg_py
from PIL import Image

MIGRATION = Path(__file__).resolve().parents[2]
REPO = MIGRATION.parents[1]


def bbox(alpha: np.ndarray) -> tuple[int, int, int, int]:
    rows, cols = np.nonzero(alpha)
    if rows.size == 0:
        return (0, 0, 0, 0)
    return (int(rows.min()), int(rows.max()), int(cols.min()), int(cols.max()))


def main() -> int:
    case, fixture, index = sys.argv[1], sys.argv[2], int(sys.argv[3])
    which = int(sys.argv[4]) if len(sys.argv) > 4 else 0
    geometry = json.loads((MIGRATION / "golden-meta" / case / "dump" / fixture / "geometry.json").read_text(encoding="utf-8"))
    layer = geometry["texts"][index]
    for number, seg in enumerate(layer["segments"]):
        print(f"段 {number}：{json.dumps(seg, ensure_ascii=False)[:300]}")
    seg = [s for s in layer["segments"] if s["type"] == "img"][which]
    golden = np.asarray(Image.open(MIGRATION / "golden" / case / "dump" / fixture / f"text_{index}.png").convert("RGBA"))
    alpha = golden[..., 3].astype(np.int32)
    rgb = golden[..., :3]
    x, y, w, h = (float(seg[key]) for key in ("x", "y", "w", "h"))
    print(f"图层 {alpha.shape[1]} × {alpha.shape[0]}；段 x {x} y {y} w {w} h {h}；图层里不透明的像素里 RGB 取值：",
          np.unique(rgb[alpha > 250].reshape(-1, 3), axis=0)[:4].tolist())
    top, bottom = max(0, int(y) - 3), min(alpha.shape[0], int(np.ceil(y + h)) + 4)
    left, right = int(x), int(x + w)
    band = alpha[top:bottom, left:right]
    print(f"黄金在图标列带（列 {left}–{right - 1}，行 {top}–{bottom - 1}）里的非零范围（相对该带）：{bbox(band)}；"
          f"非零像素 {(band > 0).sum()}，不透明像素 {(band == 255).sum()}")
    svg = REPO / "dist-electron" / "web" / "logo" / Path(seg["src"]).name
    ours = np.asarray(Image.open(io.BytesIO(bytes(resvg_py.svg_to_bytes(svg_string=svg.read_text(encoding="utf-8"), width=int(w), height=int(h))))).convert("RGBA"))[..., 3].astype(np.int32)
    print(f"resvg {w}×{h} 的非零范围：{bbox(ours)}；非零像素 {(ours > 0).sum()}，不透明像素 {(ours == 255).sum()}；"
          f"整行零的行：{int((ours.sum(axis=1) == 0).sum())}，整列零的列：{int((ours.sum(axis=0) == 0).sum())}")
    print("每行 alpha 总和（黄金带 vs resvg，resvg 的行按向下取整对齐）：")
    base_row = int(np.floor(y))
    for row in range(top, bottom):
        g = int(band[row - top].sum()) // 1000
        o = int(ours[row - base_row].sum()) // 1000 if 0 <= row - base_row < int(h) else -1
        print(f"  行 {row:4d}（带内 {row - top:3d}）黄金 {g:5d}k  resvg {o:5d}k  {'◀' if row - base_row < 0 or row - base_row >= int(h) else ''}")
    print("每列 alpha 总和（前 40 列）：")
    print("  黄金：" + " ".join(f"{int(band[:, c].sum()) // 100:3d}" for c in range(min(40, right - left))))
    print("  resvg：" + " ".join(f"{int(ours[:, c].sum()) // 100:3d}" for c in range(min(40, int(w)))))
    return 0


if __name__ == "__main__":
    sys.exit(main())
