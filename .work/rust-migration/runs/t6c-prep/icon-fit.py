#!/usr/bin/env python3
"""图标（SVG）的栅格对照：黄金文字图层里的 ``img`` 段是 Chromium 112 用 ``drawImage`` 画的，这里用 resvg 按段里的
宽高画同一个 SVG，和黄金图层的 alpha 比。图标段的 x 恒为整数、y 几乎都是小数，所以试三种落法：
四舍五入到整像素、向下取整、按小数部分做双线性重采样（Skia 画图片的缺省采样）。

用法（仓库根目录）::

    uv run --with resvg-py --with numpy --with pillow python3 .work/rust-migration/runs/t6c-prep/icon-fit.py [--verbose]
"""

from __future__ import annotations

import io
import json
import sys
from collections import Counter
from pathlib import Path

import numpy as np
import resvg_py
from PIL import Image

MIGRATION = Path(__file__).resolve().parents[2]
REPO = MIGRATION.parents[1]
LOGO_DIR = REPO / "dist-electron" / "web" / "logo"
VARIANTS = ("四舍五入", "向下取整", "双线性")


def score(ours: np.ndarray, golden: np.ndarray) -> dict:
    a, b = ours.astype(np.int32), golden.astype(np.int32)
    mask_a, mask_b = a >= 128, b >= 128
    union = int((mask_a | mask_b).sum())
    diff = np.abs(a - b)
    return {"全同": bool((diff == 0).all()), "iou": float((mask_a & mask_b).sum() / union) if union else 1.0,
            "mad": float(diff.mean()), "max": int(diff.max()), "n16": int((diff > 16).sum())}


def raster(svg: Path, width: int, height: int) -> np.ndarray:
    png_bytes = resvg_py.svg_to_bytes(svg_string=svg.read_text(encoding="utf-8"), width=width, height=height)
    return np.asarray(Image.open(io.BytesIO(bytes(png_bytes))).convert("RGBA"))[..., 3].astype(np.float64)


def main() -> int:
    verbose = "--verbose" in sys.argv
    fractions: dict[str, Counter] = {key: Counter() for key in ("x", "y", "w", "h")}
    totals: dict[str, list[dict]] = {variant: [] for variant in VARIANTS}
    count = 0
    for geometry in sorted((MIGRATION / "golden-meta").glob("*/dump/*/geometry.json")):
        # 路径是 golden-meta/<用例>/dump/<夹具>/geometry.json。
        case, fixture = geometry.parents[2].name, geometry.parents[0].name
        layers = json.loads(geometry.read_text(encoding="utf-8"))["texts"]
        for index, layer in enumerate(layers):
            icons = [seg for seg in layer["segments"] if seg["type"] == "img"]
            if not icons:
                continue
            png = MIGRATION / "golden" / case / "dump" / fixture / f"text_{index}.png"
            if not png.exists():
                continue
            golden = np.asarray(Image.open(png).convert("RGBA"))[..., 3].astype(np.float64)
            for seg in icons:
                count += 1
                for key in ("x", "y", "w", "h"):
                    fractions[key][round(float(seg[key]) % 1, 2)] += 1
                x, y, w, h = (float(seg[key]) for key in ("x", "y", "w", "h"))
                if x != int(x) or w != int(w) or h != int(h):
                    print(f"不是整数：{case}/{fixture}/text_{index} x {x} w {w} h {h}")
                    continue
                svg = LOGO_DIR / Path(seg["src"]).name
                if not svg.exists():
                    print(f"找不到 {svg}", file=sys.stderr)
                    continue
                if w == 0 or h == 0:
                    print(f"零尺寸：{case}/{fixture}/text_{index} {Path(seg['src']).name} {w}×{h}")
                    continue
                try:
                    base = raster(svg, int(w), int(h))
                except ValueError as error:
                    print(f"resvg 报错（{error}）：{case}/{fixture}/text_{index} {Path(seg['src']).name} {w}×{h}")
                    continue
                # 黄金里图标占的行范围：从 floor(y) 到 ceil(y) + h，只比落在画布里的那块。
                top = int(np.floor(y))
                bottom = min(golden.shape[0], top + int(h) + 1)
                left, right = int(x), min(golden.shape[1], int(x) + int(w))
                crop = golden[top:bottom, left:right]
                frac = y - top
                outputs = {}
                for variant, offset in (("四舍五入", int(np.floor(y + 0.5))), ("向下取整", top)):
                    canvas = np.zeros_like(crop)
                    shifted = canvas[offset - top:offset - top + int(h)]
                    shifted[:] = base[:shifted.shape[0], :shifted.shape[1]]
                    outputs[variant] = canvas
                canvas = np.zeros_like(crop)
                for shift, weight in ((0, 1.0 - frac), (1, frac)):
                    if weight == 0.0:
                        continue
                    target = canvas[shift:shift + int(h)]
                    target += weight * base[:target.shape[0], :target.shape[1]]
                outputs["双线性"] = canvas
                line = f"  {case:22s} {fixture:28s} text_{index} {Path(seg['src']).name:18s} {int(w)}×{int(h)} y {y:<8g}"
                for variant in VARIANTS:
                    result = score(np.rint(outputs[variant]), crop)
                    totals[variant].append(result)
                    if verbose:
                        line += f"  {variant} 交并比 {result['iou']:.4f} 平均差 {result['mad']:.3f}"
                if verbose:
                    print(line)
    print("小数部分的分布：", {key: dict(sorted(value.items())) for key, value in fractions.items()})
    print(f"图标段 {count} 个。各种落法的成绩：")
    for variant in VARIANTS:
        rows = totals[variant]
        if not rows:
            continue
        ious = sorted(row["iou"] for row in rows)
        print(f"  {variant}：{len(rows)} 个，全同 {sum(row['全同'] for row in rows)}，交并比 min {ious[0]:.4f} 中位 {ious[len(ious) // 2]:.4f}，"
              f"平均绝对差 max {max(row['mad'] for row in rows):.3f}，差超过 16 的像素 max {max(row['n16'] for row in rows)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
