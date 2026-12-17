#!/usr/bin/env python3
"""把黄金文字图层与纯 Rust 候选模型（无 hinting 轮廓 + 横竖加粗 + Skia 亮度公式）并排放大，存成一张对比图。

三行从上到下：黄金、候选模型、两者之差（放大四倍，白底黑字处差为零，越黑差越大）。最左一小块是原尺寸的黄金。

用法（仓库根目录）::

    uv run --with uharfbuzz --with fonttools --with numpy --with skia-python --with pillow python3 \\
        .work/rust-migration/runs/t6p-prep/compare-image.py <用例> <夹具> <图层序号> <放大倍数> <输出文件名> [--mode dark:0.5:0.5:0.5]
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
MIGRATION = HERE.parents[1]


def load(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def gray(alpha: np.ndarray, zoom: int) -> Image.Image:
    """alpha 转成白底黑字的图并按最近邻放大。"""
    image = Image.fromarray(255 - alpha).convert("L")
    return image.resize((image.width * zoom, image.height * zoom), Image.NEAREST)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("case")
    parser.add_argument("fixture")
    parser.add_argument("index", type=int)
    parser.add_argument("zoom", type=int)
    parser.add_argument("output")
    parser.add_argument("--mode", default="dark:0.5:0.5:0.5")
    args = parser.parse_args()
    snap = load("raster_snap", HERE / "raster-snap.py")
    fit = load("text_raster_fit", MIGRATION / "tools/text-raster-fit.py")
    reference = fit.load_reference()
    model = reference.Model("skia", "skia")
    dump = MIGRATION / "golden-meta" / args.case / "dump" / args.fixture
    layer = json.loads((dump / "geometry.json").read_text(encoding="utf-8"))["texts"][args.index]
    golden = np.asarray(Image.open(MIGRATION / "golden" / args.case / "dump" / args.fixture / f"text_{args.index}.png").convert("RGBA"))[..., 3]
    ours = snap.tone(snap.draw_layer(fit, reference, model, layer, layer["w"], golden.shape[0], args.mode, 0.05))
    diff = np.clip(np.abs(golden.astype(np.int32) - ours.astype(np.int32)) * 4, 0, 255).astype(np.uint8)
    result = snap.score(ours, golden)
    rows = [gray(golden, args.zoom), gray(ours, args.zoom), Image.fromarray(255 - diff).convert("L").resize(
        (golden.shape[1] * args.zoom, golden.shape[0] * args.zoom), Image.NEAREST)]
    gap = 12
    sheet = Image.new("L", (rows[0].width, sum(r.height for r in rows) + gap * (len(rows) - 1)), 160)
    y = 0
    for row in rows:
        sheet.paste(row, (0, y))
        y += row.height + gap
    sheet.save(HERE / args.output)
    size = reference.parse_font(layer["segments"][0]["font"])[2]
    print(f"{args.case}/{args.fixture}/text_{args.index} 字号 {size:.2f} 图层 {layer['w']}x{golden.shape[0]} 模式 {args.mode}："
          f"交并比 {result['iou']:.4f} 平均差 {result['mad']:.3f} 最大差 {result['max']}；已存 {HERE / args.output}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
