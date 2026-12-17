#!/usr/bin/env python3
"""对每个图标段拟合「相邻两行混合」的权重和方向，弄清 Chromium 把整数尺寸的位图画到小数 y 时用的采样约定。

对每个段，底图（resvg，显式 viewBox + 非均匀拉伸，见 ``icon-fit3.py``）按
``canvas[k] = (1 - w) · base[k] + w · base[k + d]``（d = +1 向下混，d = -1 向上混，越界的行当 0）
在 w = 0, 1/64, …, 1 上扫，取平均绝对差最小的组合，再和 ``w = y 的小数部分、d = +1`` 这个缺省模型比。

用法（仓库根目录）::

    uv run --with resvg-py --with numpy --with pillow python3 .work/rust-migration/runs/t6c-prep/icon-fit4.py [--verbose]
"""

from __future__ import annotations

import io
import json
import re
import sys
from pathlib import Path

import numpy as np
import resvg_py
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
from icon_fit3_shim import patch, raster, length  # noqa: E402

MIGRATION = Path(__file__).resolve().parents[2]
REPO = MIGRATION.parents[1]
LOGO_DIR = REPO / "dist-electron" / "web" / "logo"
STEPS = 64


def mix(base: np.ndarray, rows: int, w: float, direction: int) -> np.ndarray:
    canvas = np.zeros((rows, base.shape[1]))
    for k in range(rows):
        if 0 <= k < base.shape[0]:
            canvas[k] += (1.0 - w) * base[k]
        if 0 <= k + direction < base.shape[0]:
            canvas[k] += w * base[k + direction]
    return canvas


def main() -> int:
    verbose = "--verbose" in sys.argv
    hits = 0
    rows_total = 0
    best_mads, default_mads = [], []
    directions = {1: 0, -1: 0, 0: 0}
    for geometry in sorted((MIGRATION / "golden-meta").glob("*/dump/*/geometry.json")):
        case, fixture = geometry.parents[2].name, geometry.parents[0].name
        layers = json.loads(geometry.read_text(encoding="utf-8"))["texts"]
        for index, layer in enumerate(layers):
            for seg in (s for s in layer["segments"] if s["type"] == "img"):
                png = MIGRATION / "golden" / case / "dump" / fixture / f"text_{index}.png"
                if not png.exists():
                    continue
                golden = np.asarray(Image.open(png).convert("RGBA"))[..., 3].astype(np.float64)
                x, y, w, h = (float(seg[key]) for key in ("x", "y", "w", "h"))
                if x != int(x) or w != int(w) or h != int(h) or w == 0 or h == 0:
                    continue
                top, frac = int(np.floor(y)), y - int(np.floor(y))
                if frac == 0:
                    continue
                crop = golden[top:min(golden.shape[0], top + int(h) + 1), int(x):int(x) + int(w)]
                if crop.shape[0] != int(h) + 1 or crop.shape[1] != int(w):
                    continue
                svg_path = LOGO_DIR / Path(seg["src"]).name
                svg = svg_path.read_text(encoding="utf-8")
                root = re.search(r"<svg\b[^>]*>", svg).group(0)
                box = re.search(r'viewBox="([^"]+)"', root)
                par = re.search(r'preserveAspectRatio="([^"]+)"', root)
                if box:
                    vb = tuple(float(v) for v in box.group(1).replace(",", " ").split())
                    par = par.group(1) if par else "xMidYMid meet"
                else:
                    width, _ = length(root, "width")
                    height, _ = length(root, "height")
                    vb, par = (0.0, 0.0, width, height), "none"
                try:
                    base = raster(patch(svg, (int(w), int(h)), vb, vb, par), (int(w), int(h)))
                except ValueError as error:
                    print(f"resvg 报错（{error}）：{case}/{fixture}/text_{index} {svg_path.name} {w}×{h}")
                    continue
                rows_total += 1
                default_mads.append(float(np.abs(mix(base, int(h) + 1, frac, 1) - crop).mean()))
                best = (float("inf"), 0.0, 0)
                for direction in (1, -1):
                    for step in range(STEPS + 1):
                        wgt = step / STEPS
                        mad = float(np.abs(mix(base, int(h) + 1, wgt, direction) - crop).mean())
                        if mad < best[0]:
                            best = (mad, wgt, direction)
                best_mads.append(best[0])
                directions[best[2]] += 1
                hit = best[2] == 1 and abs(best[1] - frac) <= 0.5 / STEPS + 1e-9
                hits += hit
                if verbose or not hit:
                    print(f"  {'  ' if hit else '≠ '} {case:20s} {fixture:26s} text_{index} {svg_path.name:16s} {int(w)}×{int(h)} y {y:<9g} "
                          f"小数 {frac:.2f} → 最优 w {best[1]:.3f} 方向 {best[2]:+d}，平均差 缺省 {default_mads[-1]:.3f} 最优 {best[0]:.3f}")
    print(f"小数 y 的图标段 {rows_total} 个；最优权重 = y 的小数部分且向下的 {hits} 个；最优方向计数 {directions}")
    print(f"平均绝对差：缺省模型 中位 {np.median(default_mads):.3f} 最大 {max(default_mads):.3f}；各自最优 中位 {np.median(best_mads):.3f} 最大 {max(best_mads):.3f}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
