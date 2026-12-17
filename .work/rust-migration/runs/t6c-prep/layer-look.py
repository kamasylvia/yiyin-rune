#!/usr/bin/env python3
"""把一个文字图层用探针二的流程画出来，和黄金并排存成图，再试几种画法（错切方向、基线相位）看哪种对得上。

用法（仓库根目录）::

    uv run --with pyobjc-framework-Cocoa --with pyobjc-framework-Quartz --with pyobjc-framework-CoreText \\
        --with uharfbuzz --with fonttools --with numpy --with skia-python --with pillow python3 \\
        .work/rust-migration/runs/t6c-prep/layer-look.py --case temp-italic-color --fixture sony_a7m4_square --index 2
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

MIGRATION = Path(__file__).resolve().parents[2]
TOOLS = MIGRATION / "tools"


def load(name: str):
    spec = importlib.util.spec_from_file_location(name, TOOLS / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--case", default="temp-italic-color")
    parser.add_argument("--fixture", default="sony_a7m4_square")
    parser.add_argument("--index", type=int, default=2)
    parser.add_argument("--fit-lut", action="store_true", help="按颜色套预混合查表后再比")
    args = parser.parse_args()
    reference = load("text-reference")
    reference.SIZE_MODE = "f32-trunc"
    fit = load("text-raster-fit")
    probe = load("cg-raster-probe2")
    model = reference.Model("skia", "skia")
    layer = json.loads((MIGRATION / "golden-meta" / args.case / "dump" / args.fixture / "geometry.json").read_text(
        encoding="utf-8"))["texts"][args.index]
    for seg in layer["segments"]:
        if seg["type"] == "text":
            print(f"段 {seg['value']!r:40s} 字体 {seg['font']}  颜色 {seg['color']}  x {seg['x']} y {seg['y']}")
            for face, synthetic, skew, glyphs in fit.glyph_runs(reference, model, seg["font"], seg["value"]):
                print(f"    字面 {face.name} 合成粗体 {synthetic} 错切 {skew} 字形数 {len(glyphs)}")
        else:
            print(f"段 类型 {seg['type']} src {seg.get('src')}")
    golden = np.asarray(Image.open(MIGRATION / "golden" / args.case / "dump" / args.fixture / f"text_{args.index}.png").convert("RGBA"))[..., 3]
    print(f"图层 {layer['w']} × {golden.shape[0]}，黄金有墨迹的像素 {(golden > 0).sum()}")
    out = MIGRATION / "runs/t6c-prep" / f"look-{args.case}-{args.fixture}-text_{args.index}"
    out.mkdir(parents=True, exist_ok=True)
    Image.fromarray(np.dstack([np.full_like(golden, 255)] * 3 + [golden]), "RGBA").save(out / "golden.png")
    best = {"smooth": True, "linear": True, "quant": "floor", "shift": 0.125, "skew": -0.25}
    for skew in (-0.25, 0.0, 0.25):
        for shift_y in (0.0, 0.125, 0.5):
            # 纵向偏移直接加在段的基线上（探针的相位函数对 x、y 用同一个偏移）。
            moved = json.loads(json.dumps(layer))
            for seg in moved["segments"]:
                if seg["type"] == "text":
                    seg["y"] += shift_y
            canvas = np.zeros(golden.shape, dtype=np.float64)
            colors = sorted({seg["color"] for seg in layer["segments"] if seg["type"] == "text"})
            for color in colors:
                ours8 = probe.to_u8(probe.render(reference, fit, model, moved, layer["w"], golden.shape[0], dict(best, skew=skew), color))
                if args.fit_lut and ours8.any():
                    _, table, _, _ = probe.fit_lut(ours8, golden)
                    ours8 = np.array(table, dtype=np.uint8)[ours8]
                applied = ours8.astype(np.float64) / 255.0
                canvas = applied + canvas * (1.0 - applied)
            print(f"错切 {skew:+.2f} 纵向偏移 {shift_y:.3f} 查表 {args.fit_lut}: {probe.score(probe.to_u8(canvas), golden)}")
            if skew == -0.25 and shift_y == 0.0:
                Image.fromarray(np.dstack([np.full_like(golden, 255)] * 3 + [probe.to_u8(canvas)]), "RGBA").save(out / "ours.png")
    print(f"图存到 {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
