#!/usr/bin/env python3
"""T6c 预研探针二：按 Skia m110 的 macOS 字形缩放器（``src/ports/SkScalerContext_mac_ct.cpp``）的流程，
用 CoreGraphics 逐字形生成掩码，再拼成文字图层，看能否与黄金文字图逐像素相同。

流程（Chromium 112 用的就是这一套）：

1. 每个字形先用 CoreText 取边界，加上亚像素相位后向外取整，四边再各扩 1 像素，得到一个小位图；
2. 小位图是不透明的 RGB，底色纯白，用纯黑画字形；打开抗锯齿，允许亚像素定位、不做量化；
3. 每个通道线性化：``(c × c + 128) / 255``（抵消 CoreGraphics 的 gamma 2.0）；
4. 取亮度 ``((255 - r) × 54 + (255 - g) × 183 + (255 - b) × 19) >> 8``，就是掩码；
5. 字形的横向相位四舍五入到 1/4 像素（先加 1/8 再 floor），基线四舍五入到整像素，按 src-over 叠到图层上。

字体平滑开不开、线性化做不做、相位怎么量化、落点前加不加半个相位步长，这几项用 ``--grid`` 各取两档扫一遍。

用法（仓库根目录）::

    uv run --with pyobjc-framework-Cocoa --with pyobjc-framework-Quartz --with pyobjc-framework-CoreText \\
        --with uharfbuzz --with fonttools --with numpy --with skia-python --with pillow python3 \\
        .work/rust-migration/tools/cg-raster-probe2.py [--case default] [--fixture sony_a7m4_square] [--grid] [--all]
"""

from __future__ import annotations

import argparse
import importlib.util
import itertools
import json
import math
import sys
from pathlib import Path

import numpy as np
import Quartz
import CoreText
from PIL import Image

MIGRATION = Path(__file__).resolve().parent.parent
GOLDEN = MIGRATION / "golden"
GOLDEN_META = MIGRATION / "golden-meta"
POSTSCRIPT = {"PingFang.ttc": {3: "PingFangSC-Regular", 11: "PingFangSC-Semibold"},
              "Menlo.ttc": {0: "Menlo-Regular", 1: "Menlo-Bold", 2: "Menlo-Italic", 3: "Menlo-BoldItalic"}}
RGB_SPACE = Quartz.CGColorSpaceCreateDeviceRGB()
BITMAP_INFO = Quartz.kCGBitmapByteOrder32Host | Quartz.kCGImageAlphaNoneSkipFirst
LINEAR = np.array([(c * c + 128) // 255 for c in range(256)], dtype=np.int64)
IDENTITY = np.arange(256, dtype=np.int64)


def load(name: str):
    spec = importlib.util.spec_from_file_location(name, MIGRATION / "tools" / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def make_font(face, size: float):
    name, _, index = face.name.partition("#")
    if name in POSTSCRIPT:
        return CoreText.CTFontCreateWithName(POSTSCRIPT[name][int(index)], size, None)
    url = Quartz.CFURLCreateFromFileSystemRepresentation(
        None, str(face.path).encode("utf-8"), len(str(face.path).encode("utf-8")), False)
    cg_font = Quartz.CGFontCreateWithDataProvider(Quartz.CGDataProviderCreateWithURL(url))
    return CoreText.CTFontCreateWithGraphicsFont(cg_font, size, None, None)


def glyph_mask(font, gid: int, subx: float, suby: float, skew: float, setting: dict):
    """一个小位图的掩码与它的整像素偏移 left、top（相对字形原点，y 向下）。没有墨迹返回 None。

    ``skew`` 是 CoreGraphics 文字矩阵的 c（Skia 的 ``MatrixToCGAffineTransform`` 取 ``c = -skewX``，合成斜体就是 +0.25）。
    按 Skia m110 的做法：边界框先过这个变换（``CGRectApplyAffineTransform``），落点过逆变换。"""
    result = CoreText.CTFontGetBoundingRectsForGlyphs(font, CoreText.kCTFontOrientationHorizontal, [gid], None, 1)
    # pyobjc 返回 (总边界 CGRect, 各字形的边界数组)。
    rect = result[0] if isinstance(result, tuple) else result
    rx, ry, rw, rh = rect.origin.x, rect.origin.y, rect.size.width, rect.size.height
    if rw == 0 or rh == 0:
        return None
    if skew:
        low, high = sorted((skew * ry, skew * (ry + rh)))
        rx, rw = rx + low, rw + (high - low)
    x = rx
    y = -ry - rh
    left_i, top_i = math.floor(x), math.floor(y)
    right_i, bottom_i = math.ceil(x + rw + subx), math.ceil(y + rh + suby)
    left, top = left_i - 1, top_i - 1
    width, height = right_i - left_i + 2, bottom_i - top_i + 2
    # Skia 的小位图上下文取「不小于字形尺寸的 2 的幂」，字形画在它的最下面几行；``ctx`` 选 pow2 就照这个做。
    if setting.get("ctx") == "pow2":
        context_width = 1 << (width - 1).bit_length()
        context_height = 1 << (height - 1).bit_length()
    else:
        context_width, context_height = width, height
    context = Quartz.CGBitmapContextCreate(None, context_width, context_height, 8, context_width * 4, RGB_SPACE, BITMAP_INFO)
    Quartz.CGContextSetRGBFillColor(context, 1.0, 1.0, 1.0, 1.0)
    Quartz.CGContextFillRect(context, Quartz.CGRectMake(0, 0, context_width, context_height))
    Quartz.CGContextSetAllowsFontSubpixelQuantization(context, False)
    Quartz.CGContextSetShouldSubpixelQuantizeFonts(context, False)
    Quartz.CGContextSetAllowsFontSubpixelPositioning(context, True)
    Quartz.CGContextSetShouldSubpixelPositionFonts(context, True)
    Quartz.CGContextSetTextDrawingMode(context, Quartz.kCGTextFill)
    Quartz.CGContextSetGrayFillColor(context, 0.0, 1.0)
    Quartz.CGContextSetShouldAntialias(context, True)
    Quartz.CGContextSetShouldSmoothFonts(context, bool(setting["smooth"]))
    # Skia 的文字矩阵：直体是单位矩阵；斜体时横向错切。位图按行读出来第 0 行就是最上一行，不用翻转。
    Quartz.CGContextSetTextMatrix(context, Quartz.CGAffineTransformMake(1.0, 0.0, skew, 1.0, 0.0, 0.0))
    # 落点在设备空间里算出来，再映射回文字空间（x 文字 = x 设备 − skew × y 设备）。
    device_y = top + height - suby
    point = Quartz.CGPointMake(-left + subx - skew * device_y, device_y)
    CoreText.CTFontDrawGlyphs(font, [gid], [point], 1, context)
    image = Quartz.CGBitmapContextCreateImage(context)
    raw = np.frombuffer(bytes(Quartz.CGDataProviderCopyData(Quartz.CGImageGetDataProvider(image))), dtype=np.uint8)
    pixels = raw.reshape(context_height, context_width, 4).astype(np.int64)[context_height - height:, :width]
    table = LINEAR if setting["linear"] else IDENTITY
    linear = table[pixels[..., :3]]
    r, g, b = 255 - linear[..., 2], 255 - linear[..., 1], 255 - linear[..., 0]
    mask = ((r * 54 + g * 183 + b * 19) >> 8).astype(np.float64) / 255.0
    return mask, left, top


def phase(position: float, setting: dict) -> tuple[int, float]:
    """横向的整像素落点与量化后的相位（四舍五入到 1/4 像素：先加半个相位步长再向下取整）。"""
    shifted = position + setting.get("shift", 0.0)
    base = math.floor(shifted)
    frac = shifted - base
    units = frac * 4
    units = math.floor(units) if setting["quant"] == "floor" else math.floor(units + 0.5)
    return base, (units % 4) / 4


def baseline(y: float) -> tuple[int, float]:
    """纵向的落点与相位：基线四舍五入到整像素，没有纵向相位（Skia 的 ``SkGlyphPositionRoundingSpec`` 对横向文字的规格）。
    实测依据：基线在半像素上的两个图层（129.5、30.5）按取整后才对得上。"""
    return math.floor(y + 0.5), 0.0


def render(reference, fit, model, layer: dict, width: int, height: int, setting: dict, color: str | None = None) -> np.ndarray:
    """返回图层的 alpha（0 到 1 的浮点，y 向下）。给了 ``color`` 就只画这个颜色的文字段。
    合成粗体的字形这里不画（那是 Skia 自己描边的路径，另做）。"""
    canvas = np.zeros((height, width), dtype=np.float64)
    cache: dict = {}
    for seg in layer["segments"]:
        if seg["type"] != "text" or (color is not None and seg["color"] != color):
            continue
        size = reference.parse_font(seg["font"])[2]
        for face, synthetic, skew, glyphs in fit.glyph_runs(reference, model, seg["font"], seg["value"]):
            if not glyphs or synthetic:
                continue
            font = make_font(face, size)
            skew_value = setting["skew"] if skew else 0.0
            for gid, pen_x in glyphs:
                bx, subx = phase(seg["x"] + float(pen_x), setting)
                by, suby = baseline(seg["y"])
                key = (face.name, size, gid, subx, suby, skew_value)
                if key not in cache:
                    cache[key] = glyph_mask(font, gid, subx, suby, skew_value, setting)
                item = cache[key]
                if item is None:
                    continue
                mask, left, top = item
                x0, y0 = bx + left, by + top
                x1, y1 = x0 + mask.shape[1], y0 + mask.shape[0]
                cx0, cy0 = max(0, x0), max(0, y0)
                cx1, cy1 = min(width, x1), min(height, y1)
                if cx1 <= cx0 or cy1 <= cy0:
                    continue
                piece = mask[cy0 - y0:cy1 - y0, cx0 - x0:cx1 - x0]
                region = canvas[cy0:cy1, cx0:cx1]
                canvas[cy0:cy1, cx0:cx1] = piece + region * (1.0 - piece)
    return canvas


def to_u8(canvas: np.ndarray) -> np.ndarray:
    return np.rint(canvas * 255).astype(np.uint8)


def to_luma(gamma: float, v: float) -> float:
    """Skia 的 SkColorSpaceLuminance：gamma 为 0 是 sRGB，1 是线性，其余是幂。"""
    if gamma == 0:
        return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4
    return v ** gamma


def from_luma(gamma: float, luma: float) -> float:
    if gamma == 0:
        return luma * 12.92 if luma <= 0.0031308 else 1.055 * luma ** (1 / 2.4) - 0.055
    return luma ** (1 / gamma)


def preblend_table(src_i: int, contrast: float = 0.0, gamma: float = 0.0) -> list[int]:
    """Skia 的 ``SkTMaskGamma_build_correcting_lut``：让文字按线性光合成到「源色的补色」这个猜想的底色上。"""
    src = src_i / 255.0
    dst = 1.0 - src
    lin_src, lin_dst = to_luma(gamma, src), to_luma(gamma, dst)
    adjusted = contrast * lin_dst
    table = []
    for i in range(256):
        raw = i / 255.0
        srca = raw + (1.0 - raw) * adjusted * raw
        if abs(src - dst) < 1 / 256:
            table.append(round(255 * srca))
            continue
        lin_out = lin_src * srca + (1 - srca) * lin_dst
        table.append(round(255 * (from_luma(gamma, lin_out) - dst) / (src - dst)))
    return table


def fit_lut(ours: np.ndarray, golden: np.ndarray) -> tuple[int, list[int], int, float]:
    """在 8 个源色档里找与经验映射逐项一致的那一档。返回 (源色索引, 表, 最大偏差, 经验映射的干净程度)。"""
    mapping: dict[int, tuple[int, int]] = {}
    for value in range(256):
        selected = golden[ours == value]
        if selected.size < 3:
            continue
        values, counts = np.unique(selected, return_counts=True)
        mapping[value] = (int(values[counts.argmax()]), int(selected.size))
    clean = 0.0
    weight = 0
    best = (0, preblend_table(0), 256, 0.0)
    for k in range(8):
        src_i = (k << 5) | (k << 2) | (k >> 1)
        table = preblend_table(src_i)
        deviation = max(abs(table[value] - target) for value, (target, _) in mapping.items())
        share = sum(count for value, (target, count) in mapping.items() if table[value] == target) / max(
            1, sum(count for _, count in mapping.values()))
        if deviation < best[2] or (deviation == best[2] and share > best[3]):
            best = (src_i, table, deviation, share)
    return best


def score(ours: np.ndarray, golden: np.ndarray) -> dict:
    a, b = ours.astype(np.int32), golden.astype(np.int32)
    mask_a, mask_b = a >= 128, b >= 128
    union = int((mask_a | mask_b).sum())
    diff = np.abs(a - b)
    return {"全同": bool((diff == 0).all()), "iou": float((mask_a & mask_b).sum() / union) if union else 1.0,
            "mad": float(diff.mean()), "max": int(diff.max()), "差1": int((diff == 1).sum()), "n16": int((diff > 16).sum())}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--case", default="default")
    parser.add_argument("--fixture", default="sony_a7m4_square")
    parser.add_argument("--grid", action="store_true", help="把几项设置各取两档扫一遍")
    parser.add_argument("--all", action="store_true", help="跑用例下全部夹具")
    parser.add_argument("--fit-lut", action="store_true", help="按文字颜色逐段套预混合查表，并报查表后的分数")
    parser.add_argument("--ctx", choices=("exact", "pow2"), default="exact", help="小位图上下文的尺寸：刚好字形大小，或 Skia 那样的 2 的幂")
    args = parser.parse_args()
    reference = load("text-reference")
    reference.SIZE_MODE = "f32-trunc"
    fit = load("text-raster-fit")
    model = reference.Model("skia", "skia")
    best = {"smooth": True, "linear": True, "quant": "floor", "shift": 0.125, "skew": 0.25, "ctx": args.ctx}
    grid = [dict(zip(("smooth", "linear", "quant", "shift"), values)) | {"skew": 0.25}
            for values in itertools.product((True, False), (True, False), ("floor", "round"), (0.0, 0.125))]
    settings = grid if args.grid else [best]
    if args.fit_lut:
        settings = [dict(best, fit_lut=True)]
    fixtures = sorted((GOLDEN_META / args.case / "dump").iterdir()) if args.all else [GOLDEN_META / args.case / "dump" / args.fixture]
    totals: dict[str, list[dict]] = {}
    for dump in fixtures:
        layers = json.loads((dump / "geometry.json").read_text(encoding="utf-8"))["texts"]
        for index, layer in enumerate(layers):
            if any(seg["type"] != "text" for seg in layer["segments"]) or any(
                    reference.parse_font(seg["font"])[0] and "PingFang" not in seg["font"] for seg in layer["segments"]):
                continue  # 图标段、合成粗体的图层这里不画
            png = GOLDEN / args.case / "dump" / dump.name / f"text_{index}.png"
            if not png.exists():
                continue
            golden = np.asarray(Image.open(png).convert("RGBA"))[..., 3]
            colors = sorted({seg["color"] for seg in layer["segments"] if seg["type"] == "text"})
            for setting in settings:
                if setting.get("fit_lut"):
                    # Skia 按每段文字的颜色各选一张预混合查表：逐颜色画、逐颜色套表，再按 src-over 合起来。
                    canvas = np.zeros(golden.shape, dtype=np.float64)
                    notes = []
                    for color in colors:
                        ours8 = to_u8(render(reference, fit, model, layer, layer["w"], golden.shape[0], setting, color))
                        if not ours8.any():
                            continue
                        src_i, table, deviation, share = fit_lut(ours8, golden)
                        applied = np.array(table, dtype=np.uint8)[ours8].astype(np.float64) / 255.0
                        canvas = applied + canvas * (1.0 - applied)
                        notes.append(f"{color}→源色 {src_i}（偏差 {deviation}，干净度 {share:.3f}）")
                    result = score(to_u8(canvas), golden)
                    print(f"  {args.case}/{dump.name}/text_{index}  " + "  ".join(notes))
                    print(f"      按颜色查表后 {result}")
                else:
                    ours = to_u8(render(reference, fit, model, layer, layer["w"], golden.shape[0], setting))
                    result = score(ours, golden)
                label = " ".join(f"{key}={setting[key]}" for key in ("smooth", "linear", "quant", "shift"))
                totals.setdefault(label, []).append(result)
            if not args.grid and not args.all and not args.fit_lut:
                target = MIGRATION / "runs/t6c-prep" / f"probe2-{args.case}-{dump.name}-text_{index}.png"
                target.parent.mkdir(parents=True, exist_ok=True)
                Image.fromarray(np.dstack([np.full_like(ours, 255)] * 3 + [ours]), "RGBA").save(target)
    for label, rows in sorted(totals.items(), key=lambda item: (max(r["max"] for r in item[1]), -sum(r["全同"] for r in item[1]))):
        print(f"{label:48s} 图层 {len(rows):3d}  全同 {sum(r['全同'] for r in rows):3d}  交并比 min {min(r['iou'] for r in rows):.4f}"
              f"  平均绝对差 max {max(r['mad'] for r in rows):.3f}  最大差 max {max(r['max'] for r in rows):3d}"
              f"  差 1 的像素 max {max(r['差1'] for r in rows):5d}  差超过 16 的像素 max {max(r['n16'] for r in rows):5d}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
