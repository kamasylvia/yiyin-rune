#!/usr/bin/env python3
"""用 HarfBuzz 整形 ``ό``，看哪些字体会把它分解成「ο + 重音」两个字形，以及重音被放到哪里。

Chromium 112 的回退实测画出来是两个分开的字形（重音在右上角 0.74 到 0.96 em 处）。这个脚本对一批字面分别在
「保留 AAT 表」与「去掉 ``morx``/``kerx``/``ankr``/``feat``/``kern``」两种情况下整形，比较字形数与墨迹框。

用法（仓库根目录）::

    uv run --with uharfbuzz --with fonttools python3 .work/rust-migration/runs/t6a-prep/omicron-probe/aat-shape.py [字符]
"""

from __future__ import annotations

import io
import sys

import uharfbuzz as hb
from fontTools.ttLib import TTFont

CHAR = sys.argv[1] if len(sys.argv) > 1 else "ό"
AAT_TAGS = ("morx", "mort", "kerx", "ankr", "feat", "kern", "trak", "lcar", "karr", "prop", "bsln")
FACES = [
    ("/System/Library/Fonts/Helvetica.ttc", range(0, 8)),
    ("/System/Library/Fonts/HelveticaNeue.ttc", range(0, 4)),
    ("/System/Library/Fonts/PingFang.ttc", range(0, 2)),
    ("/System/Library/Fonts/Menlo.ttc", range(0, 2)),
]
EXTRA_GLOBS = [
    "/System/Library/Fonts/SFNS.ttf",
    "/System/Library/Fonts/SFNSMono.ttf",
    "/System/Library/Fonts/*.ttf",
    "/System/Library/PrivateFrameworks/FontServices.framework/Resources/Fonts/*.ttf",
    "/System/Library/AssetsV2/**/SF*.ttf",
]


def shape(font: hb.Font, text: str) -> tuple[list[int], list[tuple[int, int]], tuple[float, float, float, float, float]]:
    buffer = hb.Buffer()
    buffer.add_str(text)
    buffer.guess_segment_properties()
    hb.shape(font, buffer)
    upem = font.face.upem
    pen = 0.0
    left = right = top = bottom = None
    gids, offsets = [], []
    for info, position in zip(buffer.glyph_infos, buffer.glyph_positions):
        extents = font.get_glyph_extents(info.codepoint)
        x0 = pen + position.x_offset + extents.x_bearing
        y1 = position.y_offset + extents.y_bearing
        x1, y0 = x0 + extents.width, y1 + extents.height
        left = x0 if left is None else min(left, x0)
        right = x1 if right is None else max(right, x1)
        top = y1 if top is None else max(top, y1)
        bottom = y0 if bottom is None else min(bottom, y0)
        gids.append(info.codepoint)
        offsets.append((position.x_offset, position.y_offset))
        pen += position.x_advance
    box = (pen / upem, left / upem, right / upem, top / upem, -bottom / upem)
    return gids, offsets, box


def without_aat(path: str, index: int) -> bytes:
    font = TTFont(path, fontNumber=index)
    for tag in AAT_TAGS:
        if tag in font:
            del font[tag]
    out = io.BytesIO()
    font.save(out)
    return out.getvalue()


def main() -> int:
    print(f"uharfbuzz 自带的 HarfBuzz：{hb.version_string()}")
    files = [path for path, _ in FACES]
    import glob

    for pattern in EXTRA_GLOBS:
        files += sorted(glob.glob(pattern, recursive=True))
    seen = set()
    for path in files:
        if path in seen:
            continue
        seen.add(path)
        try:
            blob = hb.Blob.from_file_path(path)
            data = bytes(blob.data)
        except Exception:  # noqa: BLE001
            continue
        count = int.from_bytes(data[8:12], "big") if data[:4] == b"ttcf" else 1
        for index in range(count):
            try:
                font = hb.Font(hb.Face(blob, index))
                if not font.get_nominal_glyph(ord(CHAR)):
                    continue
                plain = shape(font, CHAR)
                stripped = shape(hb.Font(hb.Face(hb.Blob(without_aat(path, index)))), CHAR)
            except Exception as error:  # noqa: BLE001
                continue
            tables = sorted(tag for tag in AAT_TAGS if tag in TTFont(path, fontNumber=index, lazy=True))
            flag = "  ← 分解" if len(plain[0]) != len(stripped[0]) or plain[2] != stripped[2] else ""
            print(f"{path} #{index}")
            print(f"    AAT 表 {tables}")
            print(f"    保留 AAT：字形 {plain[0]} 偏移 {plain[1]} （宽 {plain[2][0]:.4f} 左 {plain[2][1]:.4f} 右 {plain[2][2]:.4f}"
                  f" 上 {plain[2][3]:.4f} 下 {plain[2][4]:.4f}）")
            print(f"    去掉 AAT：字形 {stripped[0]} （宽 {stripped[2][0]:.4f} 左 {stripped[2][1]:.4f} 右 {stripped[2][2]:.4f}"
                  f" 上 {stripped[2][3]:.4f} 下 {stripped[2][4]:.4f}）{flag}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
