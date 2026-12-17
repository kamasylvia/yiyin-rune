#!/usr/bin/env python3
"""合成粗体加合成斜体时，Skia 到底是先描边再错切，还是先错切再描边。

T6c 的规格是「描边在去掉错切的空间里做」（读 Skia 源码定的），黄金语料里没有这个组合，对不出来。
这里用 skia-python 在 macOS 上的真实缩放器（与 Electron 同一套 Skia 端口）出「伪粗体 + 伪斜体」的字形路径当参照，
再拿同一个字形的直体路径，分别按两种顺序自己拼出来，看哪一种与参照逐像素相同：

- 甲：先描边，再错切（T6c 的规格）；
- 乙：先错切，再描边（T6c 第一轮降级路线的做法）。

用法（仓库根目录）::

    uv run --with skia-python --with numpy python3 .work/rust-migration/runs/t6c2-review/skew-stroke-order.py
"""

from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
import skia

MIGRATION = Path(__file__).resolve().parents[2]
FONT = MIGRATION.parents[1] / "web/assets/font/FrederickatheGreat.ttf"
SKEW = -0.25


def bold_ratio(size: float) -> float:
    """Skia 的伪粗体线宽系数：字号 9 以下 1/24，36 以上 1/32，中间线性。"""
    keys, values = (9.0, 36.0), (1.0 / 24.0, 1.0 / 32.0)
    if size <= keys[0]:
        return values[0]
    if size >= keys[1]:
        return values[1]
    return values[0] + (size - keys[0]) * (values[1] - values[0]) / (keys[1] - keys[0])


def font(size: float, embolden: bool, skew: float) -> skia.Font:
    made = skia.Font(skia.Typeface.MakeFromFile(str(FONT)), size)
    made.setEmbolden(embolden)
    made.setSkewX(skew)
    made.setSubpixel(True)
    made.setHinting(skia.FontHinting.kNone)
    made.setEdging(skia.Font.Edging.kAntiAlias)
    return made


def render(paths: list[skia.Path], size: float) -> np.ndarray:
    side = int(size * 3) + 2
    surface = skia.Surface(side, side)
    canvas = surface.getCanvas()
    canvas.clear(skia.ColorTRANSPARENT)
    canvas.translate(size * 0.8, size * 1.6)
    paint = skia.Paint(AntiAlias=True, Color=skia.ColorBLACK)
    for path in paths:
        canvas.drawPath(path, paint)
    return surface.makeImageSnapshot().toarray()[..., 3]


def score(a: np.ndarray, b: np.ndarray) -> str:
    mask_a, mask_b = a >= 128, b >= 128
    union = int((mask_a | mask_b).sum())
    iou = float((mask_a & mask_b).sum() / union) if union else 1.0
    diff = np.abs(a.astype(np.int32) - b.astype(np.int32))
    return f"交并比 {iou:.5f} 平均差 {diff.mean():.4f} 最大差 {int(diff.max())} 不同像素 {int((diff > 0).sum())}"


def bounds(path: skia.Path) -> str:
    rect = path.getBounds()
    return f"[{rect.left():.3f}, {rect.top():.3f}, {rect.right():.3f}, {rect.bottom():.3f}]"


def expansions(base: skia.Path, wider: skia.Path) -> tuple[float, float, float, float]:
    """wider 的包围盒比 base 四边各多出多少（左、上、右、下）。"""
    a, b = base.getBounds(), wider.getBounds()
    return (a.left() - b.left(), a.top() - b.top(), b.right() - a.right(), b.bottom() - a.bottom())


def effective_width(glyph: str, size: float, typeface, ch: str) -> float | None:
    """反推参照用的伪粗体线宽：找一个线宽，让「错切后的直体」按它描边后，包围盒四边的扩张与参照一致。"""
    skew = skia.Matrix.MakeAll(1.0, SKEW, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0)
    base = font(size, False, SKEW).getPath(glyph)
    reference = font(size, True, SKEW).getPath(glyph)
    if base is None or reference is None:
        return None
    target = expansions(base, reference)
    lo, hi = 0.0, size / 10.0
    for _ in range(40):
        width = (lo + hi) / 2.0
        paint = skia.Paint(AntiAlias=True, Style=skia.Paint.kStroke_Style, StrokeWidth=width,
                           StrokeMiter=4.0, StrokeJoin=skia.Paint.kMiter_Join, StrokeCap=skia.Paint.kButt_Cap)
        stroked = skia.Path()
        paint.getFillPath(base, stroked)
        got = expansions(base, stroked)
        if sum(got) < sum(target):
            lo = width
        else:
            hi = width
    return (lo + hi) / 2.0


def widths() -> int:
    """各个字号下，参照实际的伪粗体线宽是多少，与 Skia 的插值系数（9 像素以下 1/24，36 以上 1/32）比。"""
    typeface = skia.Typeface.MakeFromFile(str(FONT))
    for ch in "HAI1":
        gid = typeface.unicharToGlyph(ord(ch))
        row = []
        for size in (8.0, 10.0, 12.0, 14.0, 16.0, 18.0, 20.0, 24.0, 28.0, 32.0, 36.0, 40.0, 60.0):
            width = effective_width(gid, size, typeface, ch)
            assumed = size * bold_ratio(size)
            row.append(f"{size:g}:{width:.3f}/{assumed:.3f}" if width is not None else f"{size:g}:—")
        print(f"字形 {ch}（实际线宽/按插值系数应有线宽）：")
        print("    " + "  ".join(row))
    return 0


def main() -> int:
    if "--widths" in sys.argv[1:]:
        return widths()
    typeface = skia.Typeface.MakeFromFile(str(FONT))
    if typeface is None:
        print("读不到字体文件", FONT)
        return 1
    for size in (20.0, 40.0, 73.348):
        stroke_paint = skia.Paint(
            AntiAlias=True,
            Style=skia.Paint.kStroke_Style,
            StrokeWidth=size * bold_ratio(size),
            StrokeMiter=4.0,
            StrokeJoin=skia.Paint.kMiter_Join,
            StrokeCap=skia.Paint.kButt_Cap,
        )
        for ch in "HAOhye1":
            gid = typeface.unicharToGlyph(ord(ch))
            reference = font(size, True, SKEW).getPath(gid)
            upright = font(size, False, 0.0).getPath(gid)
            if reference is None or upright is None:
                continue
            skew = skia.Matrix.MakeAll(1.0, SKEW, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0)
            # 甲：先描边，再错切。
            stroke_first = skia.Path()
            stroke_paint.getFillPath(upright, stroke_first)
            a_fill = skia.Path(upright)
            a_fill.transform(skew)
            a_stroke = skia.Path(stroke_first)
            a_stroke.transform(skew)
            # 乙：先错切，再描边。
            b_fill = skia.Path(upright)
            b_fill.transform(skew)
            b_stroke = skia.Path()
            stroke_paint.getFillPath(b_fill, b_stroke)
            ref_mask = render([reference], size)
            a_mask = render([a_fill, a_stroke], size)
            b_mask = render([b_fill, b_stroke], size)
            # 只错切不加粗的参照：用来判断「对不上」是顺序问题，还是底稿轮廓本身不同。
            skew_only = font(size, False, SKEW).getPath(gid)
            base_note = "无"
            if skew_only is not None:
                base_mask = render([skew_only], size)
                base_note = f"{bounds(skew_only)} 对「错切后的直体」{bounds(b_fill)}：{score(base_mask, render([b_fill], size))}"
            print(f"字号 {size} 字形 {ch}：参照包围盒 {bounds(reference)}")
            print(f"    底稿（只错切的参照）{base_note}")
            print(f"    甲 先描边后错切 {bounds(a_fill)} / {bounds(a_stroke)}：{score(a_mask, ref_mask)}")
            print(f"    乙 先错切后描边 {bounds(b_fill)} / {bounds(b_stroke)}：{score(b_mask, ref_mask)}")
            print(f"    甲与乙之间：{score(a_mask, b_mask)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
