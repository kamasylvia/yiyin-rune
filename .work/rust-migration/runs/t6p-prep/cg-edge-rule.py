#!/usr/bin/env python3
"""反推 CoreGraphics 光栅器的纵向 hinting 规则：横画的边缘从轮廓上的 y 落到了掩码的哪一行。

对两个字面（PingFang SC 的 Regular 与 Semibold）、若干字号与基线小数，各取一批字形的CoreGraphics 掩码
（与黄金逐像素一致的那套设置），再从 fontTools 取无 hinting 的轮廓，把每个横线段的端点换算到设备坐标：

- 轮廓上横线段的 y（记作 ``Y``）；
- 掩码里这条边缘实际的位置（记作 ``Y'``）：在横线段中点所在的列上看覆盖率，上边缘取「第一行有墨的行号加上
  1 减该行覆盖率」，下边缘取「最后一行有墨的行号加上该行覆盖率」；覆盖率由掩码值按线性化公式反解；
- 同一列里相邻的上、下边缘配成横画，比较对齐前后的笔画高度。

用法（仓库根目录）::

    uv run --with uharfbuzz --with fonttools --with numpy --with pillow \\
        --with pyobjc-framework-Quartz --with pyobjc-framework-CoreText python3 \\
        .work/rust-migration/runs/t6p-prep/cg-edge-rule.py
"""

from __future__ import annotations

import importlib.util
import math
import sys
from pathlib import Path

import numpy as np

MIGRATION = Path(__file__).resolve().parents[2]
BEST = {"smooth": True, "linear": True, "quant": "floor", "shift": 0.125, "skew": 0.0, "ctx": "exact"}
CHARS = "5028AEFH中年月日"
SIZES = [12.3, 20.5, 30.03, 73.348]
FRACTIONS = [0.0, 0.5]


def load(name: str):
    spec = importlib.util.spec_from_file_location(name, MIGRATION / "tools" / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class Segments:
    """只收直线段的 pen。"""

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
        self.current = points[-1]

    def qCurveTo(self, *points):
        self.current = points[-1]

    def closePath(self):
        if self.current != self.start:
            self.segments.append((self.current, self.start))
        self.current = self.start

    def endPath(self):
        self.current = None

    def addComponent(self, *args):
        pass


def coverage(mask_value: np.ndarray) -> np.ndarray:
    """掩码值（0 到 1）反解成几何覆盖率：alpha = cov × (2 − cov)。"""
    return 1.0 - np.sqrt(np.clip(1.0 - mask_value, 0.0, 1.0))


def main() -> int:
    cg = load("cg-raster-probe2")
    reference = cg.load("text-reference")
    reference.SIZE_MODE = "f32-trunc"
    model = reference.Model("skia", "skia")
    faces = [model.family_face("PingFang SC", bold)[0] for bold in (False, True)]
    edges: list[tuple] = []
    for face in faces:
        for size in SIZES:
            font = cg.make_font(face, size)
            scale = size / face.upem
            for fraction in FRACTIONS:
                for ch in CHARS:
                    gid = face.gids[ord(ch)]
                    got = cg.glyph_mask(font, gid, 0.0, fraction, 0.0, BEST)
                    if got is None:
                        continue
                    mask, left, top = got
                    pen = Segments()
                    face.glyphs[face.order[gid]].draw(pen)
                    cov = coverage(mask)
                    for (x0, y0), (x1, y1) in pen.segments:
                        if abs(y0 - y1) * scale > 0.02:
                            continue
                        ax, bx = sorted((x0 * scale - left, x1 * scale - left))
                        if bx - ax < 2.5:
                            continue
                        col = int(math.floor((ax + bx) / 2))
                        if not (ax + 0.5 <= col < bx - 0.5):
                            continue
                        big_y = -y0 * scale + fraction - top
                        profile = cov[:, col]
                        ink = profile > 0.02
                        best = None
                        for r in range(max(1, int(big_y) - 4), min(len(profile) - 1, int(big_y) + 5)):
                            if ink[r] and not ink[r - 1]:
                                candidate = (r + (1.0 - profile[r]), "上")
                            elif ink[r] and not ink[r + 1]:
                                candidate = (r + profile[r], "下")
                            else:
                                continue
                            if best is None or abs(candidate[0] - big_y) < abs(best[0] - big_y):
                                best = candidate
                        if best is not None and abs(best[0] - big_y) <= 1.5:
                            edges.append((face.name, size, fraction, ch, best[1], big_y, best[0], col))
    print(f"共配对 {len(edges)} 条横线段")
    print(f"{'字面':>18} {'字号':>7} {'基线小数':>4} {'条数':>4} {'落在整行边界':>6} {'最大偏移':>6} {'平均|偏移|':>7}")
    groups: dict[tuple, list[tuple]] = {}
    for row in edges:
        groups.setdefault((row[0], row[1], row[2]), []).append(row)
    for (name, size, fraction), rows in sorted(groups.items(), key=lambda item: (item[0][0], item[0][1], item[0][2])):
        shifts = [abs(r[6] - round(r[6])) for r in rows]
        moved = [abs(r[6] - r[5]) for r in rows]
        print(f"{name:>18} {size:7.3f} {fraction:4.1f} {len(rows):4d} {sum(1 for s in shifts if s < 0.06):6d} "
              f"{max(moved):6.3f} {sum(moved) / len(moved):7.3f}")
    # 同一列、同一字号、同一基线小数里相邻的上、下边缘配成横画。
    print("--- 横画高度：轮廓上的高度 → 掩码里的高度（前 40 对）---")
    pairs: list[tuple] = []
    by_key: dict[tuple, list[tuple]] = {}
    for name, size, fraction, ch, kind, big_y, hinted, col in edges:
        by_key.setdefault((name, size, fraction, ch, col), []).append((big_y, hinted, kind))
    for key, items in by_key.items():
        items.sort()
        for (y0, h0, k0), (y1, h1, k1) in zip(items, items[1:]):
            if k0 == "上" and k1 == "下" and y1 - y0 < 30:
                pairs.append((key[1], y1 - y0, h1 - h0))
    pairs.sort()
    thick = [(w, h) for _, w, h in pairs if w >= 2.0]
    print(f"高度 2 像素以上的横画 {len(thick)} 对（高度差 |h−w| 的最大值 {max((abs(h - w) for w, h in thick), default=0):.3f}）："
          + "；".join(f"{w:.2f}→{h:.2f}" for w, h in thick[:36]))
    thin = [(w, h) for _, w, h in pairs if w < 2.0]
    print(f"高度不到 2 像素的横画 {len(thin)} 对：" + "；".join(f"{w:.2f}→{h:.2f}" for w, h in thin[:24]))
    # 字体的 CFF 纵向 stem 提示与观察到的落点对照。
    print("--- CFF 的 hstem（字体单位换算成设备像素，y 向下）与同一字形的边缘落点 ---")
    for face in faces:
        for size, fraction in ((73.348, 0.0), (30.03, 0.0), (12.3, 0.5)):
            scale = size / face.upem
            for ch in "5H中年":
                gid = face.gids[ord(ch)]
                charstring = face.tt["CFF "].cff[0].CharStrings[face.order[gid]]
                charstring.decompile()
                stems, args = [], []
                for token in charstring.program:
                    if isinstance(token, (int, float)) and not isinstance(token, bool):
                        args.append(token)
                        continue
                    if token in (1, 18):  # hstem / hstemhm
                        stems += list(zip(args[0::2], args[1::2]))
                    args = []
                hints = [(fraction - (start + length) * scale, fraction - start * scale) for start, length in stems]
                seen = [(round(r[5], 2), round(r[6], 2), r[4]) for r in edges if r[0] == face.name and r[1] == size and r[2] == fraction and r[3] == ch]
                print(f"{face.name} {size} 基线小数 {fraction} 字形 {ch}: hstem（上边，下边）{[(round(a, 2), round(b, 2)) for a, b in hints]}")
                print(f"    观察到的边缘（轮廓 y → 掩码 y，上/下）{seen}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
