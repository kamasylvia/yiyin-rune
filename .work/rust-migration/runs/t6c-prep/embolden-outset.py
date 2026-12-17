#!/usr/bin/env python3
"""量 Skia 自带合成粗体在某个字形上每侧实际外扩了多少，和「描边宽度 / 2」比。

用法（仓库根目录）::

    uv run --with uharfbuzz --with fonttools --with numpy --with skia-python python3 \\
        .work/rust-migration/runs/t6c-prep/embolden-outset.py <族名> <字号> <字符>
"""

from __future__ import annotations

import importlib.util
import sys
from pathlib import Path

MIGRATION = Path(__file__).resolve().parents[2]

reference = importlib.util.module_from_spec(spec := importlib.util.spec_from_file_location(
    "text_reference", MIGRATION / "tools/text-reference.py"))
spec.loader.exec_module(reference)
reference.SIZE_MODE = "f32-trunc"

family, size, char = sys.argv[1], float(sys.argv[2]), sys.argv[3]
model = reference.Model("skia", "skia")
face, _ = model.family_face(family, True)
gid = face.gids[ord(char)]
plain = face.sk_bounds(face.sk_font(size, False, False), gid)
bold = face.sk_bounds(face.sk_font(size, True, False), gid)
k = 1 / 24 if size <= 9 else 1 / 32 if size >= 36 else 1 / 24 + (size - 9) / 27 * (1 / 32 - 1 / 24)
print(f"{family} {size}px 字形 {char!r}（{gid} 号）  描边宽度 = 字号 × k = {size * k:.4f}，一半 {(size * k) / 2:.4f}")
print(f"不描边的框 (left, top, right, bottom) = {plain}")
print(f"描边后              = {bold}")
print("每侧外扩：left %.4f  top %.4f  right %.4f  bottom %.4f" % (
    plain[0] - bold[0], plain[1] - bold[1], bold[2] - plain[2], bold[3] - plain[3]))
path_plain = face.sk_font(size, False, False)[0].getPath(gid)
path_bold = face.sk_font(size, True, False)[0].getPath(gid)
print("路径的顶点数：不描边", path_plain.countPoints(), " 描边后", path_bold.countPoints(), " 轮廓类型", path_bold.getFillType())
