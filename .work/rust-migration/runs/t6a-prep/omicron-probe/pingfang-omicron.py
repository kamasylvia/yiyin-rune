#!/usr/bin/env python3
"""验证 ``κόσμε`` 的真相：Chromium 112 对 ``ό`` 没有走系统回退，而是 HarfBuzz 归一化把它分解成
``ο``（U+03BF）加组合重音（U+0301），两个字形 PingFang SC 都有；组合重音前进宽度为 0、没有字距调整，
落在 ``ο`` 的后面，所以墨迹右沿伸到 0.959 em。

Chromium 实测（100.02 像素）：粗体宽 60.0120（0.600 em）、常规与斜体宽 58.6117（0.586 em）；上沿 0.722 em。

用法（仓库根目录）::

    uv run --with uharfbuzz --with fonttools python3 .work/rust-migration/runs/t6a-prep/omicron-probe/pingfang-omicron.py
"""

from __future__ import annotations

import glob
import sys

import uharfbuzz as hb
from fontTools.ttLib import TTFont

POSTSCRIPT = {3: "PingFangSC-Regular", 11: "PingFangSC-Semibold"}
TARGET = {"PingFangSC-Regular": (0.586, 0.042, 0.932, 0.722, 0.014), "PingFangSC-Semibold": (0.600, 0.040, 0.959, 0.722, 0.014)}


def main() -> int:
    paths = sorted(glob.glob("/System/Library/AssetsV2/**/PingFang.ttc", recursive=True))
    if not paths:
        print("找不到 PingFang.ttc", file=sys.stderr)
        return 2
    path = paths[0]
    blob = hb.Blob.from_file_path(path)
    print(f"{path}  HarfBuzz {hb.version_string()}")
    for index, psname in POSTSCRIPT.items():
        face = hb.Face(blob, index)
        font = hb.Font(face)
        names = TTFont(path, fontNumber=index, lazy=True).getBestCmap()
        print(f"== #{index} {psname}：cmap 里 U+03CC {'有' if 0x03CC in names else '没有'}，U+03BF {'有' if 0x03BF in names else '没有'}，"
              f"U+0301 {'有' if 0x0301 in names else '没有'}")
        for gid in sorted({font.get_nominal_glyph(cp) for cp in (0x03BF, 0x0301, 0x03CC) if font.get_nominal_glyph(cp)}):
            advance = font.get_glyph_h_advance(gid)
            extents = font.get_glyph_extents(gid)
            print(f"   字形 {gid:6d}：前进宽度 {advance / face.upem:.4f} em  墨迹 x {extents.x_bearing / face.upem:.4f}.."
                  f"{(extents.x_bearing + extents.width) / face.upem:.4f}  y {extents.y_bearing / face.upem:.4f}.."
                  f"{(extents.y_bearing + extents.height) / face.upem:.4f}")
        for text in ("ό", "κόσμε"):
            buffer = hb.Buffer()
            buffer.add_str(text)
            buffer.guess_segment_properties()
            hb.shape(font, buffer)
            pen = 0
            left = right = top = bottom = None
            for info, position in zip(buffer.glyph_infos, buffer.glyph_positions):
                extents = font.get_glyph_extents(info.codepoint)
                x0, y1 = pen + position.x_offset + extents.x_bearing, position.y_offset + extents.y_bearing
                x1, y0 = x0 + extents.width, y1 + extents.height
                left = x0 if left is None else min(left, x0)
                right = x1 if right is None else max(right, x1)
                top = y1 if top is None else max(top, y1)
                bottom = y0 if bottom is None else min(bottom, y0)
                if text == "ό":
                    print(f"   {text!r} 字形 {info.codepoint} 前进宽度 {position.x_advance / face.upem:.4f} 偏移 ({position.x_offset}, {position.y_offset})")
                pen += position.x_advance
            if text == "ό":
                print(f"   合计：宽 {pen / face.upem:.4f} 左 {left / face.upem:.4f} 右 {right / face.upem:.4f} 上 {top / face.upem:.4f} 下 {-bottom / face.upem:.4f}"
                      f"   Chromium 实测 {TARGET[psname]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
