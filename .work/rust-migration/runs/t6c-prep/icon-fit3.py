#!/usr/bin/env python3
"""图标（SVG）的全量栅格对照。前提（由 ``icon-fit2.py`` 拟合得出）：Chromium 把没有 viewBox 的 SVG 按根元素的
width/height 当 viewBox、非均匀拉伸到目标 w × h，没有小数偏移。图标段的 x 恒为整数、y 几乎都是小数，所以这里
把底图的映射钉死（显式 viewBox + ``preserveAspectRatio=none``），再比较小数 y 的三种落法：

- ``直接``：把 SVG 按小数偏移直接画（相当于在带小数平移的矩阵下栅格化路径，不做重采样）；
- ``双线性``：先按整数位置画成位图，再按 y 的小数部分在相邻两行之间线性混合（Skia 画图片的缺省采样）；
- ``取整``：底图放到 ``floor(y + 0.5)`` 那一行。

底图用 resvg（tiny-skia 解析抗锯齿）按 1 倍画，和黄金文字图层的 alpha 比。

用法（仓库根目录）::

    uv run --with resvg-py --with numpy --with pillow python3 .work/rust-migration/runs/t6c-prep/icon-fit3.py [--verbose] [--dump]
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
VARIANTS = ("直接", "双线性", "取整")
PT = 96.0 / 72.0


def score(ours: np.ndarray, golden: np.ndarray) -> dict:
    a, b = np.rint(ours).astype(np.int32), golden.astype(np.int32)
    mask_a, mask_b = a >= 128, b >= 128
    union = int((mask_a | mask_b).sum())
    diff = np.abs(a - b)
    return {"全同": bool((diff == 0).all()), "iou": float((mask_a & mask_b).sum() / union) if union else 1.0,
            "mad": float(diff.mean()) * golden.size / max(1, int((mask_a | mask_b).sum())), "raw": float(diff.mean()),
            "max": int(diff.max()), "n16": int((diff > 16).sum())}


def length(root: str, key: str) -> tuple[float, str]:
    match = re.search(rf'\b{key}="([^"]+)"', root)
    value = match.group(1) if match else ""
    unit = "pt" if value.endswith("pt") else "px"
    return (float(value.rstrip("pt")) * (PT if unit == "pt" else 1.0), unit)


def patch(svg: str, target: tuple[int, int], origin: tuple[float, float], viewbox: tuple[float, float, float, float], par: str) -> str:
    """把根元素改成显式 viewBox、指定目标像素尺寸的版本；``origin`` 是 viewBox 左上角（用户单位）。"""
    root = re.search(r"<svg\b[^>]*>", svg).group(0)
    new_root = re.sub(r"\s(viewBox|preserveAspectRatio|width|height)=\"[^\"]*\"", "", root)[:-1]
    new_root += (f' viewBox="{origin[0]} {origin[1]} {viewbox[2]} {viewbox[3]}" preserveAspectRatio="{par}" '
                 f'width="{target[0]}" height="{target[1]}">')
    return svg.replace(root, new_root, 1)


def raster(svg: str, target: tuple[int, int]) -> np.ndarray:
    png = resvg_py.svg_to_bytes(svg_string=svg, width=target[0], height=target[1])
    return np.asarray(Image.open(io.BytesIO(bytes(png))).convert("RGBA"))[..., 3].astype(np.float64)


def main() -> int:
    verbose, dump = "--verbose" in sys.argv, "--dump" in sys.argv
    totals: dict[str, list[dict]] = {variant: [] for variant in VARIANTS}
    count = compared = 0
    worst: list[tuple[float, str]] = []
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
                svg = svg_path.read_text(encoding="utf-8")
                root = re.search(r"<svg\b[^>]*>", svg).group(0)
                width, uw = length(root, "width")
                height, uh = length(root, "height")
                box = re.search(r'viewBox="([^"]+)"', root)
                par = re.search(r'preserveAspectRatio="([^"]+)"', root)
                if box:
                    vb = tuple(float(v) for v in box.group(1).replace(",", " ").split())
                    par = par.group(1) if par else "xMidYMid meet"
                    # viewBox 的宽高是用户单位；原 SVG 的 width/height 若用 pt，用户单位与 pt 同值，换成 px 只改目标尺寸的换算。
                    vb_w, vb_h = vb[2], vb[3]
                else:
                    vb, par, vb_w, vb_h = (0.0, 0.0, width, height), "none", width, height
                # 自然尺寸（px）→ 目标像素：没有 viewBox 时就是 width/height；有 viewBox 时宽高属性就是自然尺寸。
                natural = (width, height)
                top = int(np.floor(y))
                frac = y - top
                left, right = int(x), min(golden.shape[1], int(x) + int(w))
                bottom = min(golden.shape[0], top + int(h) + (1 if frac > 0 else 0))
                crop = golden[top:bottom, left:right]
                try:
                    outputs = {}
                    # 直接：viewBox 原点纵向抬 frac × (vb_h / h) 个用户单位，画布多一行。
                    if frac > 0:
                        direct = raster(patch(svg, (int(w), int(h) + 1), (vb[0], vb[1] - frac * vb_h / h), vb, par), (int(w), int(h) + 1))
                    else:
                        direct = raster(patch(svg, (int(w), int(h)), vb, vb, par), (int(w), int(h)))
                    base = raster(patch(svg, (int(w), int(h)), vb, vb, par), (int(w), int(h)))
                    outputs["直接"] = direct[:crop.shape[0], :crop.shape[1]]
                    canvas = np.zeros((crop.shape[0], crop.shape[1]))
                    for shift, weight in ((0, 1.0 - frac), (1, frac)):
                        if weight == 0.0:
                            continue
                        target = canvas[shift:shift + int(h)]
                        target += weight * base[:target.shape[0], :target.shape[1]]
                    outputs["双线性"] = canvas
                    canvas = np.zeros((crop.shape[0], crop.shape[1]))
                    offset = int(np.floor(y + 0.5)) - top
                    target = canvas[max(0, offset):max(0, offset) + int(h)]
                    target[:] = base[:target.shape[0], :target.shape[1]]
                    outputs["取整"] = canvas
                except ValueError as error:
                    print(f"resvg 报错（{error}）：{case}/{fixture}/text_{index} {svg_path.name} {w}×{h}")
                    continue
                compared += 1
                line = f"  {case:20s} {fixture:26s} text_{index} {svg_path.name:16s} {int(w)}×{int(h)} y {y:<9g}"
                for variant in VARIANTS:
                    result = score(outputs[variant], crop)
                    totals[variant].append(result)
                    worst.append((result["iou"], f"{variant} {case}/{fixture}/text_{index} {svg_path.name} {int(w)}×{int(h)} y {y:g}"))
                    if verbose:
                        line += f"  {variant} 交并比 {result['iou']:.4f} 平均差 {result['raw']:.2f} 最大 {result['max']} 超16 {result['n16']}"
                if verbose:
                    print(line)
                if dump:
                    folder = MIGRATION / "runs" / "t6c-prep" / f"icon-{case}-{fixture}-text_{index}"
                    folder.mkdir(parents=True, exist_ok=True)
                    Image.fromarray(np.rint(crop).astype(np.uint8), "L").save(folder / "golden.png")
                    for variant in VARIANTS:
                        Image.fromarray(np.rint(outputs[variant]).astype(np.uint8), "L").save(folder / f"ours-{variant}.png")
    print(f"图标段 {count} 个，比了 {compared} 个。各落法的成绩：")
    for variant in VARIANTS:
        rows = totals[variant]
        if not rows:
            continue
        ious = sorted(row["iou"] for row in rows)
        print(f"  {variant}：全同 {sum(row['全同'] for row in rows)}，交并比 min {ious[0]:.4f} 中位 {ious[len(ious) // 2]:.4f}，"
              f"平均绝对差（按图标非零面积归一）max {max(row['mad'] for row in rows):.3f} 中位 {sorted(row['mad'] for row in rows)[len(rows) // 2]:.3f}，"
              f"最大差 max {max(row['max'] for row in rows)}，差超过 16 的像素 max {max(row['n16'] for row in rows)}")
    worst.sort()
    for variant in VARIANTS:
        rows = [(row["iou"], label) for row, (_, label) in zip(totals[variant], [w for w in worst if w[1].startswith(variant + " ")])]
        print(f"{variant} 最差的 5 个：")
        for iou, label in sorted(rows)[:5]:
            print(f"  交并比 {iou:.4f}  {label}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
