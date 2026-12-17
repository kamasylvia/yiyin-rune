#!/usr/bin/env python3
"""量 CoreGraphics 字形掩码的传递函数：固定字形、扫横向相位，把「几何覆盖率」与「掩码值」成对列出来。

黄金掩码是 Skia 从 CoreGraphics 的 LCD 掩码转出来的 A8（``tools/cg-raster-probe2.py`` 那套设置逐像素复现了黄金）。
要判断纯 Rust 该照抄哪条链，得先知道这条链对一条直边到底做了什么：

- 竖边（纵列）：取「H」的左竖画，几何覆盖率 = 这一步长为 1 像素的窗口与竖画的重叠长度；掩码值取竖画中段几行的平均；
- 横边（横行）：取「H」左竖画的顶边，几何覆盖率 = 这一行与竖画的重叠高度；掩码值取竖画正中那一列。

用法（仓库根目录）::

    uv run --with uharfbuzz --with fonttools --with numpy --with pillow \\
        --with pyobjc-framework-Cocoa --with pyobjc-framework-Quartz --with pyobjc-framework-CoreText python3 \\
        .work/rust-migration/runs/t6p-prep/cg-transfer.py [--chars H] [--sizes 30.03,73.348] [--phases 8]
"""

from __future__ import annotations

import argparse
import importlib.util
import sys
from pathlib import Path

import numpy as np

MIGRATION = Path(__file__).resolve().parents[2]
BEST = {"smooth": True, "linear": True, "quant": "floor", "shift": 0.125, "skew": 0.0, "ctx": "exact"}
LINEAR = np.array([(c * c + 128) // 255 for c in range(256)], dtype=np.int64)


def load(name: str):
    spec = importlib.util.spec_from_file_location(name, MIGRATION / "tools" / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class Segments:
    """只收直线段的 pen（圆曲线在这里用不到的字形上不出现）。"""

    def __init__(self) -> None:
        self.segments: list[tuple] = []
        self.current = None
        self.start = None

    def moveTo(self, pt):
        self.current = self.start = pt

    def lineTo(self, pt):
        self.segments.append((self.current, pt))
        self.current = pt

    def curveTo(self, *points):
        raise RuntimeError("这个探针只用直线轮廓的字形")

    def qCurveTo(self, *points):
        raise RuntimeError("这个探针只用直线轮廓的字形")

    def closePath(self):
        if self.current != self.start:
            self.segments.append((self.current, self.start))
        self.current = self.start

    def endPath(self):
        self.current = None

    def addComponent(self, *args):
        raise RuntimeError("这个探针只用没有部件引用的字形")


def spans(segments: list[tuple], axis: str, at: float, lo: float, hi: float) -> list[tuple[float, float]]:
    """扫描线与多边形的交点按非零绕组配成区间。axis = "x" 时固定 x = at 求 y 上的区间，反之亦然。"""
    crossings = []
    for (a, b) in segments:
        if axis == "x":
            (x0, y0), (x1, y1) = a, b
            if (y0 <= at < y1) or (y1 <= at < y0):
                crossings.append((x0 + (at - y0) * (x1 - x0) / (y1 - y0), 1 if y1 > y0 else -1))
        else:
            (x0, y0), (x1, y1) = a, b
            if (x0 <= at < x1) or (x1 <= at < x0):
                crossings.append((y0 + (at - x0) * (y1 - y0) / (x1 - x0), 1 if x1 > x0 else -1))
    crossings.sort()
    spans, winding, begin = [], 0, 0.0
    for position, direction in crossings:
        if winding == 0:
            begin = position
        winding += direction
        if winding == 0:
            spans.append((begin, position))
    return [(max(a, lo), min(b, hi)) for a, b in spans if b > lo and a < hi]


def coverage(spans_list: list[tuple[float, float]]) -> float:
    return sum(b - a for a, b in spans_list)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--chars", default="H")
    parser.add_argument("--sizes", default="30.03,73.348")
    parser.add_argument("--phases", type=int, default=8)
    args = parser.parse_args()
    cg = load("cg-raster-probe2")
    reference = cg.load("text-reference")
    reference.SIZE_MODE = "f32-trunc"
    model = reference.Model("skia", "skia")
    faces = [(bold, model.family_face("PingFang SC", bold)[0]) for bold in (False, True)]
    for bold, face in faces:
        for size in (float(v) for v in args.sizes.split(",")):
            font = cg.make_font(face, size)
            scale = size / face.upem
            for ch in args.chars:
                gid = face.gids[ord(ch)]
                pen = Segments()
                face.glyphs[face.order[gid]].draw(pen)
                # 全部换到设备坐标（y 向下，原点在基线）：后面扫描线、边界、窗口都在同一套坐标里算。
                segments = [((a[0] * scale, -a[1] * scale), (b[0] * scale, -b[1] * scale)) for a, b in pen.segments]
                xs = [p[0] for seg in segments for p in seg]
                ys = [p[1] for seg in segments for p in seg]
                x_min, x_max = min(xs), max(xs)
                y_min, y_max = min(ys), max(ys)
                # 竖画：避开横杠，在高度 20% 与 80% 等处各取一条扫描线，挑区间数最多的那条（横杠之外是两段）。
                best_row = None
                for frac in (0.2, 0.8, 0.25, 0.75):
                    row_spans = spans(segments, "x", y_min + frac * (y_max - y_min), -1e9, 1e9)
                    if best_row is None or len(row_spans) > len(best_row[1]):
                        best_row = (y_min + frac * (y_max - y_min), row_spans)
                row_y, row_spans = best_row
                stem_l, stem_r = min(row_spans)
                col_x = (stem_l + stem_r) / 2.0
                print(f"=== {face.name} 字号 {size} 字形 {ch}：竖画 x ∈ [{stem_l:.3f}, {stem_r:.3f}]，顶 y = {y_min:.3f}，底 y = {y_max:.3f}；扫描行 y = {row_y:.3f}")
                for step in range(args.phases):
                    subx = step / args.phases
                    got = cg.glyph_mask(font, gid, subx, 0.0, 0.0, BEST)
                    if got is None:
                        continue
                    mask, left, top = got
                    rows = [r for r in range(mask.shape[0]) if row_y - top - 1.5 <= r <= row_y - top + 1.5]
                    parts = []
                    for col in range(int(np.floor(stem_l + subx - left)) - 2, int(np.floor(stem_r + subx - left)) + 4):
                        geo = max(0.0, min(col + 1.0, stem_r + subx - left) - max(float(col), stem_l + subx - left))
                        value = float(np.mean([mask[r, col] for r in rows])) * 255.0
                        parts.append(f"列{col:+d} 几何 {geo * 255:6.1f} 掩码 {value:6.1f}")
                    print(f"  相位 {subx:.3f}：" + " | ".join(parts))
                # 横边：竖画正中那一列，顶边上下各几行。
                for step in (0,):
                    got = cg.glyph_mask(font, gid, 0.0, 0.0, 0.0, BEST)
                    if got is None:
                        continue
                    mask, left, top = got
                    col = int(np.floor(col_x - left))
                    parts = []
                    for r in range(int(np.floor(y_min - top)) - 2, int(np.floor(y_min - top)) + 4):
                        geo = max(0.0, min(r + 1.0, y_max - top) - max(float(r), y_min - top))
                        parts.append(f"行{r:+d} 几何 {geo * 255:6.1f} 掩码 {mask[r, col] * 255.0:6.1f}")
                    print(f"  顶边（列 {col}）：" + " | ".join(parts))
                    parts = []
                    for r in range(int(np.floor(y_max - top)) - 3, int(np.floor(y_max - top)) + 2):
                        geo = max(0.0, min(r + 1.0, y_max - top) - max(float(r), y_min - top))
                        parts.append(f"行{r:+d} 几何 {geo * 255:6.1f} 掩码 {mask[r, col] * 255.0:6.1f}")
                    print(f"  底边（列 {col}）：" + " | ".join(parts))
    return 0


if __name__ == "__main__":
    sys.exit(main())
