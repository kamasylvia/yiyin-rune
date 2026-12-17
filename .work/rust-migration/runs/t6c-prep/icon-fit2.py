#!/usr/bin/env python3
"""用 resvg 把图标的变换钉死后做拟合：给没有 viewBox 的 SVG 显式加上 ``viewBox="ox oy W H"``，
``preserveAspectRatio`` 与 ``width``/``height`` 决定用户坐标到像素的映射，然后和黄金图层比。
目的是弄清 Chromium 把没有 viewBox 的 SVG 画进 ``w × h`` 时用的是什么映射（非均匀拉伸还是等比居中），
以及有没有小数偏移。

做法：按 8 倍超采样画出来再按 8×8 取平均，近似解析抗锯齿的覆盖率。

用法（仓库根目录）::

    uv run --with resvg-py --with numpy --with pillow python3 .work/rust-migration/runs/t6c-prep/icon-fit2.py <用例> <夹具> <图层号> [段序号] [--grid 步数]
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
SS = 8


def score(ours: np.ndarray, golden: np.ndarray) -> tuple[float, float, int, int]:
    a, b = ours.astype(np.int32), golden.astype(np.int32)
    union = int(((a >= 128) | (b >= 128)).sum())
    diff = np.abs(a - b)
    return (float(((a >= 128) & (b >= 128)).sum() / union) if union else 1.0, float(diff.mean()), int(diff.max()), int((diff > 16).sum()))


def render(svg: str, origin: tuple[float, float], size: tuple[int, int], target: tuple[int, int], par: str) -> np.ndarray:
    """把根元素改成带 viewBox 的版本，按 ``target`` 的 8 倍画，再降采样成 ``target`` 大小的 alpha。"""
    width, height = size
    root = re.search(r"<svg\b[^>]*>", svg).group(0)
    new_root = re.sub(r"\s(viewBox|preserveAspectRatio|width|height)=\"[^\"]*\"", "", root)[:-1]
    new_root += f' viewBox="{origin[0]} {origin[1]} {width} {height}" preserveAspectRatio="{par}" width="{target[0]}" height="{target[1]}">'
    patched = svg.replace(root, new_root, 1)
    png = resvg_py.svg_to_bytes(svg_string=patched, width=target[0] * SS, height=target[1] * SS)
    alpha = np.asarray(Image.open(io.BytesIO(bytes(png))).convert("RGBA")).astype(np.float64)[..., 3]
    return alpha.reshape(target[1], SS, target[0], SS).mean(axis=(1, 3)) / 255.0


def main() -> int:
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    step = float(next((a.split("=")[1] for a in sys.argv if a.startswith("--grid=")), "0.125"))
    case, fixture, index = args[0], args[1], int(args[2])
    which = int(args[3]) if len(args) > 3 else 0
    geometry = json.loads((MIGRATION / "golden-meta" / case / "dump" / fixture / "geometry.json").read_text(encoding="utf-8"))
    seg = [s for s in geometry["texts"][index]["segments"] if s["type"] == "img"][which]
    golden = np.asarray(Image.open(MIGRATION / "golden" / case / "dump" / fixture / f"text_{index}.png").convert("RGBA"))[..., 3].astype(np.float64)
    x, y, w, h = (float(seg[key]) for key in ("x", "y", "w", "h"))
    svg_path = REPO / "dist-electron" / "web" / "logo" / Path(seg["src"]).name
    svg = svg_path.read_text(encoding="utf-8")
    root = re.search(r"<svg\b[^>]*>", svg).group(0)
    width, height = (float(re.search(rf'\b{k}="([^"]+)"', root).group(1).replace("pt", "")) for k in ("width", "height"))
    target = (int(w), int(h))
    if y != int(y):
        print("这个段的 y 不是整数，先只处理 y 为整数的段。")
        return 1
    crop = golden[int(y):int(y) + int(h), int(x):int(x) + int(w)]
    print(f"{Path(seg['src']).name}：自然 {width}×{height}，目标 {w}×{h}，缩放 x {w / width:.6f} y {h / height:.6f}")
    for par in ("none", "xMidYMid meet", "xMidYMid slice"):
        iou, mad, big, n16 = score(np.rint(render(svg, (0, 0), (width, height), target, par) * 255), crop)
        print(f"  {par:16s} 原点 (0, 0)：交并比 {iou:.4f} 平均绝对差 {mad:.3f} 最大差 {big} 差超过 16 的像素 {n16}")
    # 在设备像素里按 step 扫偏移：dx 像素对应 viewBox 原点 x 减 dx × 宽比。
    print(f"按 {step} 像素步长扫偏移（preserveAspectRatio=none）：")
    results = []
    n = int(round(1.0 / step))
    for iy in range(-n, n + 1):
        for ix in range(-n, n + 1):
            dx, dy = ix * step, iy * step
            origin = (-dx * width / w, -dy * height / h)
            iou, mad, big, n16 = score(np.rint(render(svg, origin, (width, height), target, "none") * 255), crop)
            results.append((mad, iou, big, n16, dx, dy))
    results.sort()
    for mad, iou, big, n16, dx, dy in results[:8]:
        print(f"  偏移 ({dx:+.3f}, {dy:+.3f})：交并比 {iou:.4f} 平均绝对差 {mad:.3f} 最大差 {big} 差超过 16 的像素 {n16}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
