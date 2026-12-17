#!/usr/bin/env python3
"""rustybuzz 这一路整形对老式 ``kern`` 表的行为：拿 HarfBuzz 15（与 rustybuzz 的移植同源）整形 Neoneon 的几组字母对，
比较「保留 AAT 表」与「去掉 AAT 表」的前进宽度。宽度不变就说明这张表对整形没有作用，改名是多余的。

用法（仓库根目录）::

    uv run --with uharfbuzz --with fonttools python3 .work/rust-migration/runs/t6a-prep/omicron-probe/kern-check.py
"""

from __future__ import annotations

import io
import sys

import uharfbuzz as hb
from fontTools.ttLib import TTFont

FONT_DIR = "/Volumes/UNITEK/Documents/Development/yiyin/web/assets/font"
FONTS = ["Neoneon.otf", "春风楷.ttf", "千图小兔体.ttf", "FrederickatheGreat.ttf"]
AAT_TAGS = ("morx", "mort", "kerx", "ankr", "feat", "kern", "trak", "lcar", "karr", "prop", "bsln")
TEXTS = ["AV", "To", "LT", "Wa", "Yo", "P.", "AW", "VA", "TA", "LY", "AT", "Te", "oo", "F.", "ww", "KO", "OD", "LTa"]


def width(font: hb.Font, text: str) -> float:
    buffer = hb.Buffer()
    buffer.add_str(text)
    buffer.guess_segment_properties()
    hb.shape(font, buffer)
    return sum(position.x_advance for position in buffer.glyph_positions) / font.face.upem


def main() -> int:
    print(f"HarfBuzz {hb.version_string()}")
    for name in FONTS:
        path = f"{FONT_DIR}/{name}"
        blob = hb.Blob.from_file_path(path)
        font = hb.Font(hb.Face(blob, 0))
        tables = sorted(tag for tag in AAT_TAGS if tag in TTFont(path, lazy=True))
        stripped = TTFont(path)
        for tag in AAT_TAGS:
            if tag in stripped:
                del stripped[tag]
        out = io.BytesIO()
        stripped.save(out)
        plain = hb.Font(hb.Face(hb.Blob(out.getvalue())))
        same = 0
        pairs = 0
        changed = []
        for text in TEXTS:
            singles = sum(width(font, ch) for ch in text)
            with_aat, without = width(font, text), width(plain, text)
            pairs += 1
            same += with_aat == without
            if with_aat != singles or without != singles:
                changed.append(f"{text}: 保留 AAT {with_aat:.4f} 去掉 {without:.4f} 单字相加 {singles:.4f}")
        print(f"{name:28s} AAT 表 {tables}；{pairs} 对里保留与去掉 AAT 宽度相同的 {same} 对")
        for line in changed[:10]:
            print("    " + line)
    return 0


if __name__ == "__main__":
    sys.exit(main())
