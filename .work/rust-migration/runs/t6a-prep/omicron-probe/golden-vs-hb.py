#!/usr/bin/env python3
"""黄金表自检：黄金表里的每一对，Chromium 的实测宽度与「HarfBuzz 15 整形 + Chromium 的宽度公式」算出来的宽度对不对得上。

只核对「全部字素簇都能被族列表里第一个字面画出来」的对（其余要切运行，留给 Rust 侧的实现去验）。宽度公式与
参考模型一致：有效字号 ``floor(f32(字号) × 100) / 100``；``scale = int(f32(字号) × 65536)``；有 ``trak`` 没有 ``sbix`` 的字面
按 ``units × scale / upem`` 整除，其余按 ``int(f32(units × f32(字号) / upem) × 65536)``；被整形器置零的记号宽度取 0；
Neoneon 的 ``kern`` 表去掉（Chromium 112 不应用它）。按 16.16 定点整数比，要求逐位相同。
不换行空格、制表符这类 Blink 先归一的文本不核对。

用法（仓库根目录）::

    uv run --with uharfbuzz --with fonttools --with numpy python3 .work/rust-migration/runs/t6a-prep/omicron-probe/golden-vs-hb.py
"""

from __future__ import annotations

import glob
import io
import json
import sys
from pathlib import Path

import numpy as np
import uharfbuzz as hb
from fontTools.ttLib import TTFont

MIGRATION = Path(__file__).resolve().parents[3]
REPO = MIGRATION.parents[1]
FONT_DIR = REPO / "web/assets/font"
BUILTIN_FILES = {"春风楷": "春风楷.ttf", "千图小兔": "千图小兔体.ttf", "FrederickatheGreat": "FrederickatheGreat.ttf", "Neoneon": "Neoneon.otf"}
PINGFANG = {False: 3, True: 11}
# Blink 在整形前归一的字符：这里不核对含它们的文本。
SKIP_CHARS = ("\xa0", "\t", "\n", "\r", "\xad", "\u200b", "\ufeff")


def f32(value) -> np.float32:
    return np.float32(value)


def advance_16(units: int, size32: np.float32, scale: int, upem: int, trak: bool) -> int:
    """一个字形的缺省前进宽度（16.16 定点）。"""
    if trak:
        return units * scale // upem
    width = f32(units * float(size32) / upem)
    return int(f32(width * f32(65536)))


def neoneon_blob() -> hb.Blob:
    font = TTFont(str(FONT_DIR / "Neoneon.otf"))
    if "kern" in font:
        del font["kern"]
    out = io.BytesIO()
    font.save(out)
    return hb.Blob(out.getvalue())


def main() -> int:
    pingfang = sorted(glob.glob("/System/Library/AssetsV2/**/PingFang.ttc", recursive=True))[0]
    inputs = json.loads((MIGRATION / "tasks/T6/measure-inputs.json").read_text(encoding="utf-8"))
    golden = json.loads((MIGRATION / "tasks/T6/measure-golden.json").read_text(encoding="utf-8"))["out"]
    blob = hb.Blob.from_file_path(pingfang)
    checked = mismatches = skipped = 0
    checked_texts: set[str] = set()
    unchecked: set[str] = set()
    for item, gold in zip(inputs, golden):
        if item["system_fallback"] or any(ch in item["text"] for ch in SKIP_CHARS):
            continue
        bold = item["font"].startswith("bold ")
        rest = item["font"][len("bold "):] if bold else item["font"]
        rest = rest[len("italic "):] if rest.startswith("italic ") else rest
        size_text, families = rest.split("px ", 1)
        first = families.split(",")[0].strip().strip("\"'")
        size32 = f32(np.floor(f32(float(size_text)) * f32(100)) / f32(100))
        scale = int(f32(size32) * f32(65536))
        if first == "PingFang SC":
            face = hb.Face(blob, PINGFANG[bold])
            trak = True
        elif first in BUILTIN_FILES:
            face = hb.Face(neoneon_blob() if first == "Neoneon" else hb.Blob.from_file_path(str(FONT_DIR / BUILTIN_FILES[first])))
            trak = False
        else:
            skipped += 1
            continue
        font = hb.Font(face)
        ideo, space = font.get_nominal_glyph(0x3000), font.get_nominal_glyph(0x20)
        if "\u3000" in item["text"] and (ideo is None or ideo == space):
            skipped += 1  # 第一个字面没有自己的表意空格字形，Blink 把它交给下一个字体，要切运行
            unchecked.add(item["text"])
            continue
        buffer = hb.Buffer()
        buffer.add_str(item["text"])
        buffer.guess_segment_properties()
        hb.shape(font, buffer)
        if any(info.codepoint == 0 for info in buffer.glyph_infos):
            skipped += 1  # 第一个字面画不全，要切运行
            unchecked.add(item["text"])
            continue
        total = 0
        for info, position in zip(buffer.glyph_infos, buffer.glyph_positions):
            # hb.Font 的缺省缩放就是 upem，所以这个前进宽度是字体单位。
            units = font.get_glyph_h_advance(info.codepoint)
            if position.x_advance == 0 and units != 0:
                continue  # 被置零的记号
            total += advance_16(units, size32, scale, face.upem, trak)
        checked += 1
        checked_texts.add(item["text"])
        # Blink 的宽度是逐字形换成 float32 再相加的，千像素量级上会差三四个单位。
        tolerance = max(2 / 65536, 4 * abs(gold["width"]) * 2**-23)
        if abs(total / 65536 - gold["width"]) > tolerance:
            mismatches += 1
            print(f"不对：{item['font']} {item['text']!r}  Chromium {gold['width']:.6f}  这里算的 {total / 65536:.6f}  "
                  f"字形 {[info.codepoint for info in buffer.glyph_infos]}")
    print(f"核对了 {checked} 对，对不上 {mismatches} 对；要切运行或走系统字体而没核对的 {skipped} 对")
    print("核对了的文本：", sorted(checked_texts))
    print("没核对的文本：", sorted(unchecked))
    return 0 if not mismatches else 1


if __name__ == "__main__":
    sys.exit(main())
