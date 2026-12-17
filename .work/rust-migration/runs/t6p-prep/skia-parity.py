#!/usr/bin/env python3
"""Skia（skia-python，Skia m144）按 Chromium 112 的画法重画黄金文字图层，量它与黄金差多少。

背景：用户 2026-12-18 说纯 Rust 可以放弃，但要跨平台成立。Skia 是 Chromium 自己的文字引擎，三平台都有；
这个探针回答「换成 Skia 之后，macOS 上还能不能逐像素相同」。

做法：字形位置复用 tools/text-raster-fit.py（也就是参考模型 text-reference.py 的整形与累加层级）；透明画布，
按每段的颜色直接画，基线取整。对九个带文字的用例逐层比较：alpha 的交并比与平均绝对差、逐像素是否全同、
预乘 RGB 的平均差、两侧都不透明处的最大差。含图标段的层只比图标矩形以外的像素（图标不归 Skia 画）。

开关：
    --edging aa    字形边缘用灰度抗锯齿（kAntiAlias）
    --edging lcd   字形边缘用子像素抗锯齿（kSubpixelAntiAlias）；透明画布上 Skia 会降成「从 LCD 掩码生成 A8」
    --bold skia      合成粗体用 Skia 字体自带的（m144 的线宽，字号 36 以下与 m112 不同）
    --bold stroke112 合成粗体用画笔的「描边加填充」，线宽按 m112 的插值（画在画布上，不经过字形掩码那套亮度表）
    --bold none      不加粗（对照）

用法（仓库根目录）::

    uv run --with uharfbuzz --with fonttools --with numpy --with skia-python --with pillow python3 \\
        .work/rust-migration/runs/t6p-prep/skia-parity.py [--edging aa|lcd] [--bold skia|stroke112|none] [--verbose]
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import sys
from pathlib import Path

import numpy as np
import skia
from PIL import Image

HERE = Path(__file__).resolve().parent
MIGRATION = HERE.parents[1]
GOLDEN = MIGRATION / "golden"
GOLDEN_META = MIGRATION / "golden-meta"
CASES = "default font-chunfeng font-qiantu font-fredericka font-neoneon temp-italic-color temp-center field-sign-custom field-iso-red-big".split()


def load_fit():
    spec = importlib.util.spec_from_file_location("text_raster_fit", MIGRATION / "tools/text-raster-fit.py")
    fit = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(fit)
    return fit


def bold_ratio(size: float) -> float:
    """m112 的合成粗体系数：9 像素以下 1/24，36 像素以上 1/32，中间线性（SkTextFormatParams.h）。"""
    if size <= 9:
        return 1 / 24
    if size >= 36:
        return 1 / 32
    return 1 / 24 + (size - 9) / 27 * (1 / 32 - 1 / 24)


def render(fit, reference, model, layer: dict, width: int, height: int, option: dict) -> np.ndarray:
    """按一组设置画出图层，返回非预乘的 RGBA。与 text-raster-fit.py 的 render 相同，只是多了几项开关。"""
    surface = skia.Surface(width, height)
    canvas = surface.getCanvas()
    canvas.clear(skia.ColorTRANSPARENT)
    for seg in layer["segments"]:
        if seg["type"] != "text":
            continue
        color = fit.css_color(seg["color"])
        size = reference.parse_font(seg["font"])[2]
        for face, synthetic, skew, glyphs in fit.glyph_runs(reference, model, seg["font"], seg["value"]):
            if not glyphs:
                continue
            typeface = face.sk_font(size, synthetic, skew)[0].getTypeface()
            font = skia.Font(typeface, size)
            font.setSubpixel(True)
            font.setHinting(skia.FontHinting.kNormal)
            font.setEdging(skia.Font.Edging.kAntiAlias if option["edging"] == "aa" else skia.Font.Edging.kSubpixelAntiAlias)
            font.setSkewX(reference.SYNTHETIC_ITALIC_SKEW if skew else 0.0)
            font.setEmbolden(synthetic and option["bold"] == "skia")
            paint = skia.Paint(AntiAlias=True, Color=color)
            if synthetic and option["bold"] == "stroke112":
                paint.setStyle(skia.Paint.kStrokeAndFill_Style)
                paint.setStrokeWidth(size * bold_ratio(size))
                paint.setStrokeJoin(skia.Paint.kMiter_Join)
                paint.setStrokeMiter(4.0)
            builder = skia.TextBlobBuilder()
            builder.allocRunPos(font, [gid for gid, _ in glyphs], [skia.Point(float(pen_x), 0.0) for _, pen_x in glyphs])
            canvas.drawTextBlob(builder.make(), seg["x"], float(np.floor(seg["y"] + 0.5)), paint)
    # skia-python 的 toarray 出的就是 RGBA（text-raster-fit.py 里按 BGRA 换过一次，彩色文字才会露馅）。
    return surface.makeImageSnapshot().toarray().astype(np.uint8)


def icon_mask(layer: dict, width: int, height: int) -> np.ndarray:
    """图标段占的矩形（行列按段几何向外取整）。返回的布尔数组里，True 表示图标区，不参与比较。"""
    mask = np.zeros((height, width), dtype=bool)
    for seg in layer["segments"]:
        if seg["type"] == "text":
            continue
        rows = slice(max(0, int(np.floor(seg["y"]))), min(height, int(np.ceil(seg["y"] + seg["h"]))))
        cols = slice(max(0, int(np.floor(seg["x"]))), min(width, int(np.ceil(seg["x"] + seg["w"]))))
        mask[rows, cols] = True
    return mask


def premul(img: np.ndarray) -> np.ndarray:
    """黄金 PNG 是非预乘的；按 Chromium 导出 PNG 之前的预乘值换算回来再比。"""
    return np.rint(img[..., :3].astype(np.float64) * img[..., 3:4].astype(np.float64) / 255.0)


def score(ours: np.ndarray, golden: np.ndarray, skip: np.ndarray) -> dict:
    """alpha 与 RGB 的各项差。`ours`、`golden` 都是非预乘 RGBA；`skip` 为 True 的像素不比。"""
    keep = ~skip
    a = ours[..., 3].astype(np.int32)
    b = golden[..., 3].astype(np.int32)
    ma, mb = a[keep] >= 128, b[keep] >= 128
    union = int((ma | mb).sum())
    diff = np.abs(a - b)[keep]
    rgb_pm = np.abs(premul(ours)[keep] - premul(golden)[keep])
    opaque = keep & (ours[..., 3] == 255) & (golden[..., 3] == 255)
    rgb_plain = np.abs(ours[..., :3].astype(int) - golden[..., :3].astype(int))
    return {
        "exact": bool(np.array_equal(ours[keep], golden[keep])),
        "iou": float((ma & mb).sum() / union) if union else 1.0,
        "alpha_mad": float(diff.mean()),
        "alpha_max": int(diff.max()),
        "rgb_mad": float(rgb_pm.mean()),
        "rgb_opaque_max": int(rgb_plain[opaque].max()) if opaque.any() else 0,
    }


def summarize(title: str, items: list[dict]) -> None:
    if not items:
        return
    ious = sorted(r["iou"] for r in items)
    print(f"{title}：{len(items)} 层；RGBA 逐像素全同 {sum(r['exact'] for r in items)}；"
          f"交并比 min {ious[0]:.4f} 中位 {ious[len(ious) // 2]:.4f}；alpha 平均绝对差 max {max(r['alpha_mad'] for r in items):.3f}；"
          f"预乘 RGB 平均差 max {max(r['rgb_mad'] for r in items):.3f}；不透明处 RGB 最大差 max {max(r['rgb_opaque_max'] for r in items)}")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--edging", choices=("aa", "lcd"), default="aa")
    parser.add_argument("--bold", choices=("skia", "stroke112", "none"), default="skia")
    parser.add_argument("--verbose", action="store_true")
    args = parser.parse_args()

    fit = load_fit()
    reference = fit.load_reference()
    model = reference.Model("skia", "skia")
    option = {"edging": args.edging, "bold": args.bold}

    rows = {"常规文字": [], "合成粗体 36 像素以上": [], "合成粗体 36 像素以下": []}
    for case in CASES:
        for dump in sorted((GOLDEN_META / case / "dump").iterdir()):
            pixels = GOLDEN / case / "dump" / dump.name
            layers = json.loads((dump / "geometry.json").read_text(encoding="utf-8"))["texts"]
            for index, layer in enumerate(layers):
                png = pixels / f"text_{index}.png"
                if not png.exists():
                    continue
                golden = np.asarray(Image.open(png).convert("RGBA"))
                height, width = golden.shape[:2]
                ours = render(fit, reference, model, layer, width, height, option)
                if ours.shape != golden.shape:
                    print(f"  {case}/{dump.name}/text_{index} 尺寸不同：ours {ours.shape} golden {golden.shape}")
                    continue
                bold_sizes = [
                    reference.parse_font(seg["font"])[2]
                    for seg in layer["segments"] if seg["type"] == "text"
                    for run in fit.glyph_runs(reference, model, seg["font"], seg["value"]) if run[1]
                ]
                if not bold_sizes:
                    kind = "常规文字"
                else:
                    kind = "合成粗体 36 像素以上" if min(bold_sizes) >= 36 else "合成粗体 36 像素以下"
                result = score(ours, golden, icon_mask(layer, width, height))
                rows[kind].append(result)
                if args.verbose or (kind != "常规文字" and not result["exact"]):
                    print(f"  {case}/{dump.name}/text_{index}  {kind}  {bold_sizes}  {result}")
    print(f"设置：edging={args.edging} bold={args.bold}")
    for kind, items in rows.items():
        summarize(kind, items)
    return 0


if __name__ == "__main__":
    sys.exit(main())
