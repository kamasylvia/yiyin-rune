#!/usr/bin/env python3
"""在系统字体里找「Chromium 回退时给 ``ό`` 用的那个字形」属于哪个字面。

依据是 Chromium 112 实测（草稿探针 ``runs/t6a-prep/omicron-probe/``）：``bold 100.02px …, PingFang SC`` 下的 ``ό``
前进宽度 0.600 em、墨迹横向 0.040 到 0.959 em、上沿 0.722 em、下沿 0.014 em，与 Helvetica-Bold 自己的 ``ό``
（0.612 em、上沿 0.80 em）不是同一个字形。这个脚本把所有系统字体扫一遍，用 HarfBuzz 整形后按这四个数找形状一致的字面。

用法（仓库根目录）::

    uv run --with uharfbuzz --with fonttools python3 .work/rust-migration/runs/t6a-prep/omicron-probe/scan-fonts.py [字符]
"""

from __future__ import annotations

import glob
import sys

import uharfbuzz as hb

CHAR = sys.argv[1] if len(sys.argv) > 1 else "ό"
ROOTS = ["/System/Library/Fonts", "/System/Library/AssetsV2", "/Library/Fonts", "~/Library/Fonts"]
# Chromium 实测（单位 em）：前进宽度、墨迹左沿、右沿、上沿、下沿。
TARGET = {"width": 0.600, "left": 0.040, "right": 0.959, "ascent": 0.722, "descent": 0.014}


def files() -> list[str]:
    found: list[str] = []
    for root in ROOTS:
        for pattern in ("*.ttf", "*.ttc", "*.otf", "*.otc"):
            found += sorted(glob.glob(f"{root}/**/{pattern}", recursive=True))
    return sorted(set(found))


def shaped(font: hb.Font, text: str) -> dict | None:
    """整形后的前进宽度与墨迹框（单位 em）。字符没有字形时返回 None。 """
    if not font.get_nominal_glyph(ord(text[0])):
        return None
    buffer = hb.Buffer()
    buffer.add_str(text)
    buffer.guess_segment_properties()
    hb.shape(font, buffer)
    pen = 0.0
    left = right = top = bottom = None
    for info, position in zip(buffer.glyph_infos, buffer.glyph_positions):
        extents = font.get_glyph_extents(info.codepoint)
        # HarfBuzz 的字形范围：y_bearing 是基线到墨迹上沿的高度，height 是负的，上沿加 height 得到下沿。
        x0 = pen + position.x_offset + extents.x_bearing
        y1 = position.y_offset + extents.y_bearing
        x1, y0 = x0 + extents.width, y1 + extents.height
        left = x0 if left is None else min(left, x0)
        right = x1 if right is None else max(right, x1)
        top = y1 if top is None else max(top, y1)
        bottom = y0 if bottom is None else min(bottom, y0)
        pen += position.x_advance
    if left is None:
        return None
    upem = font.face.upem
    return {"width": pen / upem, "left": left / upem, "right": right / upem, "ascent": top / upem, "descent": -bottom / upem,
            "glyphs": [info.codepoint for info in buffer.glyph_infos]}


def face_count(data: bytes) -> int:
    """集合文件（`ttcf`）头里登记的字面数；单字体文件是 1。"""
    if data[:4] == b"ttcf" and len(data) >= 12:
        return int.from_bytes(data[8:12], "big")
    return 1


def main() -> int:
    hits = []
    seen = 0
    for path in files():
        try:
            blob = hb.Blob.from_file_path(path)
            count = face_count(bytes(blob.data))
        except Exception:  # noqa: BLE001 — 坏文件直接跳过
            continue
        for index in range(count):
            face = hb.Face(blob, index)
            font = hb.Font(face)
            try:
                row = shaped(font, CHAR)
            except Exception:  # noqa: BLE001
                row = None
            if row is None:
                continue
            seen += 1
            distance = sum(abs(row[key] - value) for key, value in TARGET.items())
            hits.append((distance, path, index, row))
    hits.sort(key=lambda item: item[0])
    print(f"覆盖 {CHAR!r}（U+{ord(CHAR):04X}）的字面共 {seen} 个；目标 {TARGET}")
    for distance, path, index, row in hits[:30]:
        glyphs = row.pop("glyphs")
        print(f"差 {distance:7.4f}  #{index:<3d} {postscript_name(path, index):40s} 字形 {glyphs}  "
              + " ".join(f"{key} {row[key]:.4f}" for key in row))
        print(f"           {path}")
    return 0


def postscript_name(path: str, index: int) -> str:
    """字面的 PostScript 名（`name` 表第 6 号），读不到时给占位。"""
    from fontTools.ttLib import TTFont

    try:
        font = TTFont(path, lazy=True, fontNumber=index)
        return next((record.toUnicode() for record in font["name"].names
                     if record.nameID == 6 and record.platformID == 3 and record.langID == 0x409), "?")
    except Exception:  # noqa: BLE001
        return "?"


if __name__ == "__main__":
    sys.exit(main())
