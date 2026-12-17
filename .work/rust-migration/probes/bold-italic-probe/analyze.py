#!/usr/bin/env python3
"""把 Electron 112 探针录到的「italic bold 减 italic」墨迹框扩张量，与两种顺序的预测逐项比。

预测用 skia-python 出同一个字形的路径：底稿是只错切的轮廓，线宽按 Skia m112 的插值系数（9 像素以下 1/24，
36 以上 1/32，中间线性；skia-python 自带的 m144 是恒定 1/32，所以这里不能直接用它的伪粗体）。

- 甲：先描边，再错切（T6c 任务书的规格）；
- 乙：先错切，再描边（Skia m112 源码读出来与 skia-python 实测的做法）。

用法（仓库根目录）::

    uv run --with skia-python --with numpy python3 .work/rust-migration/probes/bold-italic-probe/analyze.py [--family FrederickatheGreat]
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

import skia

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[3]
FONT_DIR = REPO / "web/assets/font"
FAMILY_FILES = {"春风楷": "春风楷.ttf", "千图小兔": "千图小兔体.ttf", "FrederickatheGreat": "FrederickatheGreat.ttf", "Neoneon": "Neoneon.otf"}
SKEW = -0.25


def bold_ratio(size: float) -> float:
    keys, values = (9.0, 36.0), (1.0 / 24.0, 1.0 / 32.0)
    if size <= keys[0]:
        return values[0]
    if size >= keys[1]:
        return values[1]
    return values[0] + (size - keys[0]) * (values[1] - values[0]) / (keys[1] - keys[0])


def glyph_path(path: str, size: float, ch: str, embolden: bool, skew: float) -> skia.Path | None:
    typeface = skia.Typeface.MakeFromFile(path)
    if typeface is None:
        return None
    font = skia.Font(typeface, size)
    font.setEmbolden(embolden)
    font.setSkewX(skew)
    font.setSubpixel(True)
    font.setHinting(skia.FontHinting.kNone)
    font.setEdging(skia.Font.Edging.kAntiAlias)
    return font.getPath(typeface.unicharToGlyph(ord(ch)))


def stroke_outline(path: skia.Path, width: float) -> skia.Path | None:
    paint = skia.Paint(AntiAlias=True, Style=skia.Paint.kStroke_Style, StrokeWidth=width,
                       StrokeMiter=4.0, StrokeJoin=skia.Paint.kMiter_Join, StrokeCap=skia.Paint.kButt_Cap)
    stroked = skia.Path()
    paint.getFillPath(path, stroked)
    return stroked


def expansion(base: skia.Path, candidate: skia.Path) -> tuple[float, float, float, float]:
    """candidate 的包围盒比 base 向左、向右、向上、向下各多出多少。"""
    a, b = base.getBounds(), candidate.getBounds()
    return (a.left() - b.left(), b.right() - a.right(), b.top() - a.top(), b.bottom() - a.bottom())


def union_expansion(base: skia.Path, fill: skia.Path, stroked: skia.Path) -> tuple[float, float, float, float]:
    a = base.getBounds()
    f, s = fill.getBounds(), stroked.getBounds()
    left, top = min(f.left(), s.left()), min(f.top(), s.top())
    right, bottom = max(f.right(), s.right()), max(f.bottom(), s.bottom())
    return (a.left() - left, right - a.right(), a.top() - top, bottom - a.bottom())


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--family", default="")
    args = parser.parse_args()
    result = json.loads((HERE / "result.json").read_text(encoding="utf-8"))
    print("运行时：", result["chromium"].split(") ")[-1])
    rows: dict[tuple, dict[str, dict]] = {}
    for item in result["out"]:
        rows.setdefault((item["family"], item["size"], item["ch"]), {})[item["style"]] = item
    skew = skia.Matrix.MakeAll(1.0, SKEW, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0)
    wins = {"甲": 0, "乙": 0}
    worst = {"甲": 0.0, "乙": 0.0}
    for (family, size, ch), styles in sorted(rows.items(), key=lambda kv: (kv[0][0], kv[0][1], kv[0][2])):
        if args.family and family != args.family:
            continue
        if "italic" not in styles or "italic bold" not in styles:
            continue
        italic, both = styles["italic"], styles["italic bold"]
        # 墨迹框向左、向右、向上、向下各扩张了多少。actualBoundingBoxLeft 与 Descent 本身是正的距离，
        # 墨迹向左、向下扩得越多它们越大。
        measured = (
            both["left"] - italic["left"],
            both["right"] - italic["right"],
            both["ascent"] - italic["ascent"],
            both["descent"] - italic["descent"],
        )
        path = str(FONT_DIR / FAMILY_FILES[family])
        base = glyph_path(path, float(size), ch, False, SKEW)
        upright = glyph_path(path, float(size), ch, False, 0.0)
        if base is None or upright is None:
            continue
        width = size * bold_ratio(float(size))
        # 甲：先描边，再错切。
        stroked_upright = stroke_outline(upright, width)
        skew_fill = skia.Path(upright)
        skew_fill.transform(skew)
        a_stroke = skia.Path(stroked_upright)
        a_stroke.transform(skew)
        # 乙：先错切，再描边。
        b_stroke = stroke_outline(base, width)
        pred_a = union_expansion(base, skew_fill, a_stroke)
        pred_b = union_expansion(base, skew_fill, b_stroke)
        err_a = sum(abs(m - p) for m, p in zip(measured, pred_a))
        err_b = sum(abs(m - p) for m, p in zip(measured, pred_b))
        wins["甲" if err_a < err_b else "乙"] += 1
        worst["甲"] = max(worst["甲"], max(abs(m - p) for m, p in zip(measured, pred_a)))
        worst["乙"] = max(worst["乙"], max(abs(m - p) for m, p in zip(measured, pred_b)))
        if family in ("FrederickatheGreat",) and ch in "HI1AN":
            show = lambda t: "(" + ", ".join(f"{v:+.3f}" for v in t) + ")"
            print(f"{family} {size:>6} {ch}：实测 {show(measured)}  甲 {show(pred_a)} 乙 {show(pred_b)}"
                  f"  → {'甲' if err_a < err_b else '乙'}（误差和 {min(err_a, err_b):.3f} 对 {max(err_a, err_b):.3f}）")
    print(f"更接近实测的次数：甲（先描边后错切）{wins['甲']}，乙（先错切后描边）{wins['乙']}；"
          f"单边最大误差：甲 {worst['甲']:.3f}，乙 {worst['乙']:.3f}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
