#!/usr/bin/env python3
"""T6c 预研探针：不用 Skia，直接用 CoreGraphics 画字形，看哪种做法与黄金文字图逐像素相同。

skia-python（Skia m144）对 PingFang 的 168 个图层逐像素全同，对四个内置字体（都要合成粗体）差一点（交并比 0.93–0.96）。
Chromium 112 用的是 Skia m110，差别多半在合成粗体怎么落像素：Skia 自己描边，还是让 CoreGraphics 用
「填充加描边」的文本绘制模式描边。这里对同一批字形位置试几种做法，各自与黄金比。

做法（都是 8 位只有 alpha 的位图上下文、灰度抗锯齿、允许亚像素定位）：

- A 只填充（没有合成粗体时的基准）；
- B CoreGraphics 描边：``kCGTextFillStroke``，线宽 = 字号 × 系数，斜接连接；
- C 在 B 的基础上把横向位置量化到 1/4 像素；
- D 只填充，但横向位置量化到 1/4 像素。

用法（仓库根目录）::

    uv run --with pyobjc-framework-Cocoa --with pyobjc-framework-Quartz --with pyobjc-framework-CoreText \\
        --with uharfbuzz --with fonttools --with numpy --with pillow python3 \\
        .work/rust-migration/tools/cg-raster-probe.py [--case default] [--fixture sony_a7m4_square]
"""

from __future__ import annotations

import argparse
import ctypes
import importlib.util
import json
import sys
from pathlib import Path

import numpy as np
import Quartz
import CoreText
from CoreText import CTFontCreateWithName, CTFontCreateWithGraphicsFont
from PIL import Image

MIGRATION = Path(__file__).resolve().parent.parent
GOLDEN = MIGRATION / "golden"
GOLDEN_META = MIGRATION / "golden-meta"
# 字体集合里各号字面的 PostScript 名（本语料用到的那些）。
POSTSCRIPT = {"PingFang.ttc": {3: "PingFangSC-Regular", 11: "PingFangSC-Semibold"},
              "Menlo.ttc": {0: "Menlo-Regular", 1: "Menlo-Bold", 2: "Menlo-Italic", 3: "Menlo-BoldItalic"}}


def load(name: str):
    spec = importlib.util.spec_from_file_location(name, MIGRATION / "tools" / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def embolden_width(size: float) -> float:
    """Skia 合成粗体的描边宽度：字号 9 以下 1/24，36 以上 1/32，中间线性。"""
    k = 1 / 24 if size <= 9 else 1 / 32 if size >= 36 else 1 / 24 + (size - 9) / 27 * (1 / 32 - 1 / 24)
    return size * k


def make_font(face, size: float):
    name, _, index = face.name.partition("#")
    if name in POSTSCRIPT:
        return CTFontCreateWithName(POSTSCRIPT[name][int(index)], size, None)
    url = Quartz.CFURLCreateFromFileSystemRepresentation(None, str(face.path).encode("utf-8"), len(str(face.path).encode("utf-8")), False)
    provider = Quartz.CGDataProviderCreateWithURL(url)
    cg_font = Quartz.CGFontCreateWithDataProvider(provider)
    return CTFontCreateWithGraphicsFont(cg_font, size, None, None)


def render(reference, fit, model, layer: dict, width: int, height: int, mode: dict) -> np.ndarray:
    """返回图层的 alpha（uint8，形状 高×宽，y 向下）。

    CoreGraphics 的位图上下文是 y 向上的，文字矩阵里放翻转会什么都不画，所以在 y 向上的坐标里画
    （基线取 ``画布高 - y``），画完把行颠倒过来。
    """
    context = Quartz.CGBitmapContextCreate(
        None, width, height, 8, width, Quartz.CGColorSpaceCreateDeviceGray(), Quartz.kCGImageAlphaOnly)
    Quartz.CGContextSetAllowsFontSubpixelPositioning(context, True)
    Quartz.CGContextSetAllowsFontSubpixelQuantization(context, False)
    Quartz.CGContextSetShouldAntialias(context, True)
    Quartz.CGContextSetShouldSmoothFonts(context, bool(mode.get("smooth")))
    if mode.get("smooth"):
        Quartz.CGContextSetAllowsFontSmoothing(context, True)
    if mode.get("should_api"):
        # 旧的一对接口：按说与前一对等价，但各自生效的条件可能不同。
        Quartz.CGContextSetShouldSubpixelPositionFonts(context, True)
        Quartz.CGContextSetShouldSubpixelQuantizeFonts(context, False)
    Quartz.CGContextSetGrayFillColor(context, 1.0, 1.0)
    Quartz.CGContextSetGrayStrokeColor(context, 1.0, 1.0)
    Quartz.CGContextSetLineJoin(context, Quartz.kCGLineJoinMiter)
    Quartz.CGContextSetLineCap(context, Quartz.kCGLineCapButt)
    Quartz.CGContextSetMiterLimit(context, 4.0)
    for seg in layer["segments"]:
        if seg["type"] != "text":
            continue
        size = reference.parse_font(seg["font"])[2]
        for face, synthetic, skew, glyphs in fit.glyph_runs(reference, model, seg["font"], seg["value"]):
            if not glyphs:
                continue
            font = make_font(face, size)
            Quartz.CGContextSetFont(context, font)
            Quartz.CGContextSetFontSize(context, size)
            Quartz.CGContextSetTextDrawingMode(context, Quartz.kCGTextFillStroke if (synthetic and mode.get("stroke")) else Quartz.kCGTextFill)
            Quartz.CGContextSetLineWidth(context, embolden_width(size) * mode.get("stroke_scale", 1.0))
            skew_value = {"none": 0.0, "minus": -0.25, "plus": 0.25}[mode.get("skew", "minus")] if skew else 0.0
            Quartz.CGContextSetTextMatrix(context, Quartz.CGAffineTransformMake(1.0, 0.0, skew_value, 1.0, 0.0, 0.0))
            ids = [gid for gid, _ in glyphs]
            positions = [Quartz.CGPointMake(seg["x"] + quantize(pen_x, mode.get("quantize")), height - seg["y"]) for _, pen_x in glyphs]
            # CTFontDrawGlyphs 与 CGContextShowGlyphsAtPositions 画出来一样，但 pyobjc 对后者的数组参数编组不可靠。
            CoreText.CTFontDrawGlyphs(font, ids, positions, len(ids), context) if not mode.get("cg_show") else \
                Quartz.CGContextShowGlyphsAtPositions(context, ids, positions, len(ids))
    image = Quartz.CGBitmapContextCreateImage(context)
    raw = bytes(Quartz.CGDataProviderCopyData(Quartz.CGImageGetDataProvider(image)))
    alpha = np.frombuffer(raw, dtype=np.uint8).reshape(height, width)
    del context
    # 位图的第 0 行就是图的最上一行（对应上下文里 y = 画布高的那一侧），所以不用再颠倒。
    return alpha


def quantize(x: float, step: float | None) -> float:
    return float(np.round(np.float32(x) * 4) / 4) if step else float(x)


def score(ours: np.ndarray, golden_alpha: np.ndarray) -> dict:
    a, b = ours.astype(np.int32), golden_alpha.astype(np.int32)
    mask_a, mask_b = a >= 128, b >= 128
    union = int((mask_a | mask_b).sum())
    return {"全同": bool((a == b).all()), "iou": float((mask_a & mask_b).sum() / union) if union else 1.0,
            "mad": float(np.abs(a - b).mean()), "max": int(np.abs(a - b).max()), "n16": int((np.abs(a - b) > 16).sum())}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--case", default="default")
    parser.add_argument("--fixture", default="sony_a7m4_square")
    parser.add_argument("--mode", default="", help="只跑名字以这个前缀开头的做法（有的做法会让 CoreGraphics 直接崩溃）")
    args = parser.parse_args()
    reference = load("text-reference")
    reference.SIZE_MODE = "f32-trunc"
    fit = load("text-raster-fit")
    model = reference.Model("skia", "skia")
    dump = GOLDEN_META / args.case / "dump" / args.fixture
    layers = json.loads((dump / "geometry.json").read_text(encoding="utf-8"))["texts"]
    modes = {
        "A 只填充": {},
        "G A + 字体平滑": {"smooth": True},
        "H A + 旧的亚像素接口": {"should_api": True},
        "I A + CGContextShowGlyphsAtPositions": {"cg_show": True},
        "J A + 字体平滑 + 旧接口": {"smooth": True, "should_api": True},
    }
    for index, layer in enumerate(layers):
        if any(seg["type"] != "text" for seg in layer["segments"]):
            continue
        golden = np.asarray(Image.open(GOLDEN / args.case / "dump" / args.fixture / f"text_{index}.png").convert("RGBA"))[..., 3]
        print(f"text_{index}  字体串 {layer['segments'][0]['font']}  合成粗体 {'是' if any(s['font'].startswith('bold') and 'PingFang' not in s['font'] for s in layer['segments']) else '否'}"
              f"  斜体 {'是' if any(s['font'].startswith('italic') for s in layer['segments']) else '否'}")
        for name, mode in modes.items():
            if args.mode and not name.startswith(args.mode):
                continue
            print(f"    画 {name} ……", flush=True)
            ours = render(reference, fit, model, layer, layer["w"], golden.shape[0], mode)
            if name.startswith("A "):
                # 先看整体位移：把结果上下左右挪几个像素，哪种偏移与黄金最接近。
                best = None
                for dy in range(-3, 4):
                    for dx in range(-2, 3):
                        shifted = np.zeros_like(ours)
                        ys_src = slice(max(0, -dy), min(ours.shape[0], ours.shape[0] - dy))
                        ys_dst = slice(max(0, dy), min(ours.shape[0], ours.shape[0] + dy))
                        xs_src = slice(max(0, -dx), min(ours.shape[1], ours.shape[1] - dx))
                        xs_dst = slice(max(0, dx), min(ours.shape[1], ours.shape[1] + dx))
                        shifted[ys_dst, xs_dst] = ours[ys_src, xs_src]
                        result = score(shifted, golden)
                        if best is None or result["mad"] < best[0]:
                            best = (result["mad"], dx, dy, result)
                print(f"    整体位移探测：平均绝对差最小的偏移 dx={best[1]} dy={best[2]} → {best[3]}")
            if name.startswith("A ") or name.startswith("G "):
                target = MIGRATION / "runs/t6c-prep" / f"cg-{args.case}-{args.fixture}-text_{index}-{name[0]}.png"
                target.parent.mkdir(parents=True, exist_ok=True)
                Image.fromarray(np.dstack([np.full_like(ours, 255)] * 3 + [ours]), "RGBA").save(target)
            print(f"    {name:34s} {score(ours, golden)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
