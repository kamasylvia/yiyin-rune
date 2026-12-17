#!/usr/bin/env python3
"""skia-bold112.py 的调试：拿一个合成粗体字形，分别用 Skia 自带的合成粗体与「m112 流程的仿制」各画一次，
比较着墨范围、像素分布，找出仿制版对不上的原因。只供排查，不是正式工具。

用法（仓库根目录）::

    uv run --with uharfbuzz --with fonttools --with numpy --with skia-python --with pillow python3 \\
        .work/rust-migration/runs/t6p-prep/skia-bold112-debug.py
"""

from __future__ import annotations

import importlib.util
import json
import sys
from pathlib import Path

import numpy as np
import skia
from PIL import Image

HERE = Path(__file__).resolve().parent
MIGRATION = HERE.parents[1]
CASE, FIXTURE, LAYER_INDEX = "font-neoneon", "dji_fc3582_small_dark3", 1


def load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def ink(alpha: np.ndarray) -> tuple[int, int, int, int, int]:
    rows, cols = np.nonzero(alpha > 0)
    if rows.size == 0:
        return (0, 0, 0, 0, 0)
    return (int(cols.min()), int(rows.min()), int(cols.max()), int(rows.max()), int(alpha.max()))


def main() -> int:
    b = load_module("skia_bold112", HERE / "skia-bold112.py")
    par = load_module("skia_parity", HERE / "skia-parity.py")
    fit = par.load_fit()
    reference = fit.load_reference()
    model = reference.Model("skia", "skia")
    golden = np.asarray(Image.open(MIGRATION / "golden" / CASE / "dump" / FIXTURE / f"text_{LAYER_INDEX}.png").convert("RGBA"))
    height, width = golden.shape[:2]
    layer = json.loads((MIGRATION / "golden-meta" / CASE / "dump" / FIXTURE / "geometry.json").read_text(encoding="utf-8"))["texts"][LAYER_INDEX]
    print("图层尺寸", width, height, "黄金着墨 (x0, y0, x1, y1, max)", ink(golden[..., 3]))

    seg = next(s for s in layer["segments"] if s["type"] == "text" and s["font"].startswith("bold"))
    size = reference.parse_font(seg["font"])[2]
    baseline = float(np.floor(seg["y"] + 0.5))
    runs = fit.glyph_runs(reference, model, seg["font"], seg["value"])
    face, synthetic, skew, glyphs = runs[0]
    print("字号", size, "段 x", seg["x"], "基线", baseline, "第一个整形段字形数", len(glyphs), "合成粗体", synthetic)
    typeface = face.sk_font(size, synthetic, skew)[0].getTypeface()

    # ① Skia 自带的合成粗体：aa 与 lcd 两种边缘设置。
    for edging_name, edging in (("aa", skia.Font.Edging.kAntiAlias), ("lcd", skia.Font.Edging.kSubpixelAntiAlias)):
        font = skia.Font(typeface, size)
        font.setSubpixel(True)
        font.setHinting(skia.FontHinting.kNormal)
        font.setEdging(edging)
        font.setEmbolden(True)
        surface = skia.Surface(width, height)
        canvas = surface.getCanvas()
        canvas.clear(skia.ColorTRANSPARENT)
        builder = skia.TextBlobBuilder()
        builder.allocRunPos(font, [gid for gid, _ in glyphs], [skia.Point(float(pen_x), 0.0) for _, pen_x in glyphs])
        canvas.drawTextBlob(builder.make(), seg["x"], baseline, skia.Paint(AntiAlias=True, Color=skia.ColorWHITE))
        alpha = surface.makeImageSnapshot().toarray()[..., 3]
        print(f"① Skia 自带合成粗体（{edging_name}）着墨", ink(alpha), "像素和", int(alpha.sum()))

    # ② 仿制：路径 + m112 线宽描边，先按 1 倍画在 A8 表面上看着墨，再看 4 倍采样的形状。
    font = b.make_font(typeface, size, skew, reference)
    gid, pen_x = glyphs[0]
    gx = np.float32(seg["x"]) + pen_x
    base = float(np.floor(gx + 0.125))
    phase = float(np.floor((gx + 0.125 - base) * 4)) / 4
    path = skia.Path(font.getPath(gid))
    path.offset(base + phase, baseline)
    print("首字形落点", float(gx), "整数部分", base, "相位", phase, "路径范围", path.getBounds())
    stroke = skia.Paint(AntiAlias=True, Color=skia.ColorWHITE)
    stroke.setStyle(skia.Paint.kStrokeAndFill_Style)
    stroke.setStrokeWidth(size * par.bold_ratio(size))
    stroke.setStrokeJoin(skia.Paint.kMiter_Join)
    stroke.setStrokeMiter(4.0)
    stroked = skia.Path()
    ok = stroke.getFillPath(path, stroked, None, 1.0)
    print("描边成功", ok, "描边后范围", stroked.getBounds())
    fill = skia.Paint(AntiAlias=True, Color=skia.ColorWHITE)
    one = skia.Surface.MakeRaster(skia.ImageInfo.Make(width, height, skia.kAlpha_8_ColorType, skia.kPremul_AlphaType))
    c1 = one.getCanvas()
    c1.clear(skia.ColorTRANSPARENT)
    c1.drawPath(stroked, fill)
    arr1 = one.makeImageSnapshot().toarray()
    print("② 1 倍画在 A8 表面：数组形状", arr1.shape, "着墨", ink(arr1), "像素和", int(arr1.sum()))

    m = skia.Matrix.MakeAll(4, 0, 0, 0, 1, 0, 0, 0, 1)
    print("矩阵 MakeAll(4,0,0, 0,1,0, 0,0,1) 把 (1, 2) 映到", m.mapXY(1.0, 2.0))
    four = skia.Surface.MakeRaster(skia.ImageInfo.Make(width * 4, height, skia.kAlpha_8_ColorType, skia.kPremul_AlphaType))
    c4 = four.getCanvas()
    c4.clear(skia.ColorTRANSPARENT)
    c4.setMatrix(m)
    c4.drawPath(stroked, fill)
    arr4 = four.makeImageSnapshot().toarray()
    print("   4 倍横向：数组形状", arr4.shape, "着墨", ink(arr4), "像素和", int(arr4.sum()))

    # ③ 整层用仿制流程画一遍，看着墨。
    ours = b.render(par, fit, reference, model, layer, width, height, "m112")
    print("③ 仿制流程整层 alpha 着墨", ink(ours), "像素和", int(ours.sum()), "；黄金像素和", int(golden[..., 3].sum()))
    return 0


if __name__ == "__main__":
    sys.exit(main())
