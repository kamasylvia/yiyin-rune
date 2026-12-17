#!/usr/bin/env python3
"""T6c 预研：用 skia-python 按参考模型的字形位置重画黄金的文字图层，拟合 Chromium 112 的栅格设置。

测量这一侧的规则已经钉死（``text-reference.py``），像素这一侧还有几件事要定：基线的 y 是否取整、横向是不是
亚像素定位、字形掩码用不用线性度量、表面的文字对比度与 gamma 取多少、合成粗体与斜体怎么落到像素上。
做法：对 ``golden/<用例>/dump/<夹具>/text_N.png`` 用同一批段（``geometry.json`` 里的 ``x``、``y``、字体串、颜色）
重画一遍，按「alpha 阈值 128 后的交并比」「alpha 的平均绝对差」「alpha 最大差」给每一组设置打分。

用法（仓库根目录）::

    uv run --with uharfbuzz --with fonttools --with numpy --with skia-python --with pillow python3 \\
        .work/rust-migration/tools/text-raster-fit.py [--case default] [--fixture sony_a7m4_square] [--verbose]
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

MIGRATION = Path(__file__).resolve().parent.parent
GOLDEN = MIGRATION / "golden"
GOLDEN_META = MIGRATION / "golden-meta"


def load_reference():
    spec = importlib.util.spec_from_file_location("text_reference", MIGRATION / "tools/text-reference.py")
    reference = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(reference)
    # 以模块方式导入时不会走 main() 里的参数解析，定稿的字号取法要在这里手动设上。
    reference.SIZE_MODE = "f32-trunc"
    return reference


def glyph_runs(reference, model, font_str: str, text: str):
    """一段文字里的每个整形段：返回 (字面, 合成粗体, 错切, [(字形号, 段内横坐标)])，坐标照测量的累加层级算。"""
    bold, italic, px, _ = reference.parse_font(font_str)
    candidates = [model.family_face(f, bold) for f in reference.parse_font(font_str)[3]]
    fallback: list[str] = []
    f32 = np.float32
    runs = []
    x = f32(0)
    for start, end in reference.word_ranges(text):
        word = reference.normalize_space(text[start:end])
        word_width = f32(0)
        for face, chars, synthetic, skew in model.split_runs(word, candidates, (bold, italic), fallback):
            # 段内横坐标 = 前面各词的宽度之和 + 词内前面各运行的宽度之和 + 整形给的横向偏移（照测量的累加层级）。
            origin, run_width, glyphs = word_width, f32(0), []
            for gid, adv, x_offset in reference.shape(face, chars, px):
                glyphs.append((gid, f32(f32(x + origin) + x_offset)))
                origin = f32(origin + adv)
                run_width = f32(run_width + adv)
            runs.append((face, synthetic, skew, glyphs))
            word_width = f32(word_width + run_width)
        x = f32(x + word_width)
    return runs


def css_color(color: str) -> int:
    """只支持 #rgb、#rrggbb、颜色名里本语料用到的几种。"""
    named = {"#fff": 0xFFFFFFFF, "#000": 0xFF000000, "white": 0xFFFFFFFF, "black": 0xFF000000,
             "#ff0000": 0xFFFF0000, "red": 0xFFFF0000, "#f00": 0xFFFF0000}
    if color in named:
        return named[color]
    digits = color.lstrip("#")
    if len(digits) == 3:
        digits = "".join(ch * 2 for ch in digits)
    if len(digits) != 6:
        raise SystemExit(f"不会解析颜色 {color!r}")
    return int(digits, 16) | 0xFF000000


def render(reference, model, layer: dict, width: int, height: int, setting: dict) -> np.ndarray:
    """按一组设置画出图层，返回 RGBA 的 uint8 数组（非预乘，与黄金 PNG 同一种表示）。"""
    props = None
    if setting.get("props") is not None:
        props = skia.SurfaceProps(skia.SurfaceProps.kUseDeviceIndependentFonts_Flag, skia.PixelGeometry.kUnknown_PixelGeometry)
    surface = skia.Surface.MakeRasterN32Premul(width, height, props) if props else skia.Surface(width, height)
    canvas = surface.getCanvas()
    canvas.clear(skia.ColorTRANSPARENT)
    for seg in layer["segments"]:
        if seg["type"] != "text":
            continue
        color = css_color(seg["color"])
        for face, synthetic, skew, glyphs in glyph_runs(reference, model, seg["font"], seg["value"]):
            if not glyphs:
                continue
            # 参考模型的 sk_font 返回 [字体对象, 它自己的字形框缓存]；那个对象是缓存共用的，每次按设置重新建一个。
            base_font = face.sk_font(reference.parse_font(seg["font"])[2], synthetic, skew)[0]
            font = skia.Font(base_font.getTypeface(), reference.parse_font(seg["font"])[2])
            font.setSubpixel(bool(setting.get("subpixel", True)))
            font.setHinting(skia.FontHinting.kNormal if setting.get("hinting") else skia.FontHinting.kNone)
            font.setEdging(skia.Font.Edging.kAntiAlias)
            font.setEmbolden(synthetic)
            font.setSkewX(reference.SYNTHETIC_ITALIC_SKEW if skew else 0.0)
            if setting.get("linear"):
                font.setLinearMetrics(True)
            if setting.get("no_embolden"):
                font.setEmbolden(False)
            paint = skia.Paint(AntiAlias=True, Color=color)
            if setting.get("paint_stroke"):
                # 不用字体自带的合成粗体，改成画笔的「描边加填充」，描边宽度 = 字号 × 系数。
                size = reference.parse_font(seg["font"])[2]
                k = 1 / 24 if size <= 9 else 1 / 32 if size >= 36 else 1 / 24 + (size - 9) / 27 * (1 / 32 - 1 / 24)
                paint.setStyle(skia.Paint.kStrokeAndFill_Style)
                paint.setStrokeWidth(size * k)
                paint.setStrokeJoin(skia.Paint.kMiter_Join)
                paint.setStrokeMiter(4.0)
                font.setEmbolden(False)
            builder = skia.TextBlobBuilder()
            builder.allocRunPos(font, [gid for gid, _ in glyphs], [skia.Point(float(pen_x), 0.0) for _, pen_x in glyphs])
            blob = builder.make()
            x = seg["x"]
            y = seg["y"]
            if setting.get("round_x"):
                x = float(round(x))
            if setting.get("round_y"):
                y = float(np.floor(y + 0.5))
            canvas.drawTextBlob(blob, x, y, paint)
    image = surface.makeImageSnapshot()
    # toarray 缺省就输出非预乘的值；N32 在小端机器上是 BGRA，黄金 PNG 是 RGBA，只换通道顺序。
    return image.toarray()[..., [2, 1, 0, 3]].astype(np.uint8)


def score(ours: np.ndarray, golden: np.ndarray) -> dict:
    a, b = ours[..., 3].astype(np.int32), golden[..., 3].astype(np.int32)
    mask_a, mask_b = a >= 128, b >= 128
    union = int((mask_a | mask_b).sum())
    iou = float((mask_a & mask_b).sum() / union) if union else 1.0
    diff = np.abs(a - b)
    return {"iou": iou, "mad": float(diff.mean()), "max": int(diff.max()), "n16": int((diff > 16).sum()),
            "rgb_max": int(np.abs(ours[..., :3].astype(int) - golden[..., :3].astype(int)).max())}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--case", default="default", help="用例名，逗号分隔；all 表示全部")
    parser.add_argument("--fixture", default="", help="只跑这个夹具；缺省跑用例下的全部夹具")
    parser.add_argument("--verbose", action="store_true")
    parser.add_argument("--dump", action="store_true", help="把基准设置画出的图层 PNG 存到 runs/t6c-prep/")
    parser.add_argument("--variants", action="store_true", help="只跑一个用例时多试几种合成粗体与定位的设置")
    args = parser.parse_args()
    reference = load_reference()
    model = reference.Model("skia", "skia")
    cases = sorted(p.name for p in GOLDEN_META.iterdir() if p.is_dir()) if args.case == "all" else args.case.split(",")

    base = {"round_y": True}
    settings = {
        "缺省 hinting（Skia 的 CoreText 掩码）": {**base, "hinting": True},
        "不做 hinting（纯路径填充的近似）": base,
    }
    if args.variants:
        hinted = {**base, "hinting": True}
        settings = {
            "缺省 hinting": hinted,
            "缺省 hinting + 不合成粗体": {**hinted, "no_embolden": True},
            "缺省 hinting + 画笔描边": {**hinted, "paint_stroke": True},
            "不做 hinting + 不合成粗体": {**base, "no_embolden": True},
            "缺省 hinting + 不用亚像素定位": {**hinted, "subpixel": False},
            "缺省 hinting + x 取整": {**hinted, "round_x": True},
        }
    totals: dict[str, list[dict]] = {name: [] for name in settings}
    per_case: dict[str, dict[str, list[dict]]] = {}
    layers_seen = 0
    for case in cases:
        per_case[case] = {name: [] for name in settings}
        for dump in sorted((GOLDEN_META / case / "dump").iterdir()):
            if args.fixture and dump.name != args.fixture:
                continue
            pixels = GOLDEN / case / "dump" / dump.name
            layers = json.loads((dump / "geometry.json").read_text(encoding="utf-8"))["texts"]
            for index, layer in enumerate(layers):
                # 图标段不在这里画，所以只给纯文字的图层打分。
                if any(seg["type"] != "text" for seg in layer["segments"]):
                    continue
                png = pixels / f"text_{index}.png"
                if not png.exists():
                    continue
                golden = np.asarray(Image.open(png).convert("RGBA"))
                layers_seen += 1
                for name, setting in settings.items():
                    ours = render(reference, model, layer, layer["w"], golden.shape[0], setting)
                    result = score(ours, golden)
                    totals[name].append(result)
                    per_case[case][name].append(result)
                    if args.verbose:
                        print(f"  {case}/{dump.name}/text_{index}  {name:24s} {result}")
                    if args.dump:
                        folder = MIGRATION / "runs/t6c-prep" / f"{case}-{dump.name}"
                        folder.mkdir(parents=True, exist_ok=True)
                        slug = str(list(settings).index(name))
                        Image.fromarray(ours).save(folder / f"text_{index}-v{slug}.png")
    print(f"{len(cases)} 个用例，{layers_seen} 个纯文字图层")
    for name, rows in totals.items():
        if not rows:
            continue
        ious = [r["iou"] for r in rows]
        exact = sum(1 for r in rows if r["max"] == 0)
        print(f"{name:26s} 逐像素全同 {exact}/{len(rows)}；交并比 min {min(ious):.4f} 中位 {sorted(ious)[len(ious) // 2]:.4f}"
              f" 低于 0.95 的 {sum(1 for v in ious if v < 0.95):3d} 个；alpha 平均绝对差 max {max(r['mad'] for r in rows):.3f}"
              f"（超过 6 的 {sum(1 for r in rows if r['mad'] > 6)} 个）")
    if len(cases) > 1 or args.variants:
        for case in cases:
            for name in settings:
                rows = per_case[case][name]
                if rows:
                    ious = [r["iou"] for r in rows]
                    print(f"  {case:22s} {name:26s} 全同 {sum(1 for r in rows if r['max'] == 0):2d}/{len(rows):2d}"
                          f"  交并比 min {min(ious):.4f} 中位 {sorted(ious)[len(ious) // 2]:.4f}"
                          f"  平均绝对差 max {max(r['mad'] for r in rows):.2f}  alpha 最大差 max {max(r['max'] for r in rows):3d}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
