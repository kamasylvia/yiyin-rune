#!/usr/bin/env python3
"""图标（SVG）的正式对照脚本。规则（由 ``icon-fit2.py`` / ``icon-fit4.py`` 拟合得出）：

1. Chromium 把 SVG 图标按整数尺寸 w × h 先画成位图：没有 viewBox 的 SVG 按根元素的 width/height 当 viewBox、
   非均匀拉伸（``preserveAspectRatio=none``）；有 viewBox 的按自己的 viewBox 与 preserveAspectRatio 画。
2. 再按像素中心对齐的双线性把位图画到 (x, y)：x 恒为整数所以只有纵向重采样，设 f 为 y 的小数部分、
   ``top = floor(y)``，则目标第 k 行（k = 0 对应行 top）= (1 - f) · 底图第 k 行 + f · 底图第 k - 1 行，越界的行当 0。

底图用 resvg（tiny-skia）画，和黄金文字图层的 alpha 比。

用法（仓库根目录）::

    uv run --with resvg-py --with numpy --with pillow python3 .work/rust-migration/runs/t6c-prep/icon-fit5.py [--verbose] [--dump]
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

MIGRATION = Path(__file__).resolve().parents[2]
REPO = MIGRATION.parents[1]
LOGO_DIR = REPO / "dist-electron" / "web" / "logo"


def raster(svg: str, target: tuple[int, int]) -> np.ndarray:
    """把根元素改成显式 viewBox、指定目标像素尺寸后画成 alpha（0..255）。"""
    root = re.search(r"<svg\b[^>]*>", svg).group(0)
    new_root = re.sub(r"\s(viewBox|preserveAspectRatio|width|height)=\"[^\"]*\"", "", root)[:-1]
    if box := re.search(r'viewBox="([^"]+)"', root):
        # viewBox 已有：宽高属性就是自然尺寸，原样保留它的 preserveAspectRatio（缺省 xMidYMid meet）。
        par = re.search(r'preserveAspectRatio="([^"]+)"', root)
        viewbox = box.group(1)
        new_root += f' viewBox="{viewbox}" preserveAspectRatio="{par.group(1) if par else "xMidYMid meet"}"'
    else:
        # 没有 viewBox：根元素的 width/height 当 viewBox（pt 单位换算成 px），非均匀拉伸。
        width, height = (float(re.search(rf'\b{k}="([^"]+)"', root).group(1).rstrip("pt")) for k in ("width", "height"))
        new_root += f' viewBox="0 0 {width} {height}" preserveAspectRatio="none"'
    patched = svg.replace(root, new_root + f' width="{target[0]}" height="{target[1]}">', 1)
    png = resvg_py.svg_to_bytes(svg_string=patched, width=target[0], height=target[1])
    return np.asarray(Image.open(io.BytesIO(bytes(png))).convert("RGBA"))[..., 3].astype(np.float64)


def place(base: np.ndarray, y: float, height: int, rows: int) -> np.ndarray:
    """按像素中心对齐的双线性把底图放到 y，返回从 floor(y) 起 rows 行的画布。"""
    frac = y - np.floor(y)
    canvas = np.zeros((rows, base.shape[1]))
    canvas[1:] = frac * base[:rows - 1]
    canvas[:height] += (1.0 - frac) * base[:rows]
    return canvas


def score(ours: np.ndarray, golden: np.ndarray) -> dict:
    a, b = np.rint(ours).astype(np.int32), golden.astype(np.int32)
    mask = (a >= 128) | (b >= 128)
    union = int(mask.sum())
    diff = np.abs(a - b)
    nonzero = max(1, int(((a > 0) | (b > 0)).sum()))
    return {"全同": bool((diff == 0).all()), "iou": float(((a >= 128) & (b >= 128)).sum() / union) if union else 1.0,
            "mad": float(diff.sum()) / nonzero, "max": int(diff.max()), "n16": int((diff > 16).sum()),
            "hist": np.array([(diff == 0).sum(), (diff == 1).sum(), (diff == 2).sum(), ((diff >= 3) & (diff <= 5)).sum(),
                              ((diff >= 6) & (diff <= 16)).sum(), ((diff >= 17) & (diff <= 64)).sum(), (diff > 64).sum()])}


def main() -> int:
    verbose, dump = "--verbose" in sys.argv, "--dump" in sys.argv
    totals: list[dict] = []
    count = 0
    for geometry in sorted((MIGRATION / "golden-meta").glob("*/dump/*/geometry.json")):
        # 路径是 golden-meta/<用例>/dump/<夹具>/geometry.json。
        case, fixture = geometry.parents[2].name, geometry.parents[0].name
        layers = json.loads(geometry.read_text(encoding="utf-8"))["texts"]
        for index, layer in enumerate(layers):
            for seg in (s for s in layer["segments"] if s["type"] == "img"):
                count += 1
                png = MIGRATION / "golden" / case / "dump" / fixture / f"text_{index}.png"
                if not png.exists():
                    continue
                golden = np.asarray(Image.open(png).convert("RGBA"))[..., 3].astype(np.float64)
                x, y, w, h = (float(seg[key]) for key in ("x", "y", "w", "h"))
                if x != int(x) or w != int(w) or h != int(h) or w == 0 or h == 0:
                    print(f"不是整数或为零：{case}/{fixture}/text_{index} x {x} w {w} h {h}")
                    continue
                svg_path = LOGO_DIR / Path(seg["src"]).name
                top = int(np.floor(y))
                rows = int(h) + (1 if y > top else 0)
                bottom = min(golden.shape[0], top + rows)
                crop = golden[top:bottom, int(x):int(x) + int(w)]
                try:
                    ours = place(raster(svg_path.read_text(encoding="utf-8"), (int(w), int(h))), y, int(h), bottom - top)
                except ValueError as error:
                    print(f"resvg 报错（{error}）：{case}/{fixture}/text_{index} {svg_path.name} {w}×{h}")
                    continue
                result = score(ours, crop)
                result["label"] = f"{case}/{fixture}/text_{index} {svg_path.name} {int(w)}×{int(h)} y {y:g}"
                totals.append(result)
                if verbose:
                    print(f"  {result['label']:100s} 交并比 {result['iou']:.4f} 平均差 {result['mad']:.3f} 最大差 {result['max']} 超16 {result['n16']}")
                if dump:
                    folder = MIGRATION / "runs" / "t6c-prep" / "icon-dump" / f"{case}-{fixture}-text_{index}"
                    folder.mkdir(parents=True, exist_ok=True)
                    Image.fromarray(np.rint(crop).astype(np.uint8), "L").save(folder / "golden.png")
                    Image.fromarray(np.rint(ours).astype(np.uint8), "L").save(folder / "ours.png")
    ious = sorted(row["iou"] for row in totals)
    mads = sorted(row["mad"] for row in totals)
    hist = sum(row["hist"] for row in totals)
    total = int(hist.sum())
    print(f"图标段 {count} 个，比了 {len(totals)} 个。")
    print(f"  全同 {sum(row['全同'] for row in totals)}；交并比 min {ious[0]:.4f} 中位 {ious[len(ious) // 2]:.4f}；"
          f"平均绝对差（按非零面积归一）min {mads[0]:.3f} 中位 {mads[len(mads) // 2]:.3f} max {mads[-1]:.3f}；"
          f"最大差 max {max(row['max'] for row in totals)}")
    print(f"  逐像素差值分布（共 {total} 像素）：0 → {hist[0]}，1 → {hist[1]}，2 → {hist[2]}，3–5 → {hist[3]}，6–16 → {hist[4]}，"
          f"17–64 → {hist[5]}，超过 64 → {hist[6]}")
    print("  平均绝对差最大的 6 个：")
    for row in sorted(totals, key=lambda row: -row["mad"])[:6]:
        print(f"    平均差 {row['mad']:.3f} 交并比 {row['iou']:.4f} 最大差 {row['max']}  {row['label']}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
