#!/usr/bin/env python3
"""对比两条「缺字时找系统字体」的路子，给 Rust 侧选型用。

Blink 在 macOS 上的做法是 AppKit 的私有接口 ``-[NSFont findFontLike:forString:withRange:inLanguage:]``，
基准是当前字体（yiyin 里就是字体族列表的最后一个，PingFang SC），再按基准的字重、倾斜、字号向字族要变体。
公开的等价物是 CoreText 的 ``CTFontCreateForString``。这个脚本对一批字分别问这两条路，记录各自选中的字族与字面，
再用字体文件核对它有没有这个字。结果写成 JSON，由 ``fallback-fit.py`` 拿去和 Chromium 的实测对照。

用法（仓库根目录）::

    uv run --with pyobjc-framework-Cocoa --with pyobjc-framework-Quartz --with pyobjc-framework-CoreText \\
        python3 tools/fallback-ask.py [--out 结果文件]
"""

from __future__ import annotations

import argparse
import ctypes
import glob
import json
import sys
from pathlib import Path

import AppKit
import CoreText
import Foundation
import objc

REPO = Path(__file__).resolve().parents[3]
MIGRATION = REPO / ".work/rust-migration"

# findFontLike 是 AppKit 的私有接口，pyobjc 的桥接元数据里没有它；补上签名就能按普通方法调。
objc.registerMetaDataForSelector(
    b"NSFont", b"findFontLike:forString:withRange:inLanguage:",
    {"arguments": {2: {"type": b"@"}, 3: {"type": b"@"}, 4: {"type": b"{_NSRange=QQ}"}, 5: {"type": b"@"}},
     "retval": {"type": b"@"}})

# 基准字体：字体族列表最后一个是 PingFang SC（常规、粗体两种字重），再加内置字体，看结果依不依赖基准。
BASES = {
    "PingFang SC 常规": ("PingFangSC-Regular", None),
    "PingFang SC 粗": ("PingFangSC-Semibold", None),
    "Neoneon": (str(REPO / "web/assets/font/Neoneon.otf"), 0),
    "春风楷": (str(REPO / "web/assets/font/春风楷.ttf"), 0),
    "FrederickatheGreat": (str(REPO / "web/assets/font/FrederickatheGreat.ttf"), 0),
}
# 各种文字、符号、emoji 的代表字。前几个是语料里出现过或容易出现在相机信息、自定义文字里的。
CHARS = [
    "ℤ", "∑", "∮", "√", "∞", "≈", "≤", "±", "×", "÷", "°", "€", "£", "¥", "①", "⑴", "㈱", "㎏", "㎡", "℃",
    "⅛", "ⅇ", "⌘", "⏻", "✔", "✓", "←", "⇔", "■", "●", "★", "♡", "⚡", "☣", "⚙", "⚠", "☎", "✈", "☕",
    "あ", "ア", "ヶ", "가", "ᄀ", "Ꮳ", "ก", "ค", "क", "Ж", "ж", "ȕ", "ǖ", "Ā", "å", "é", "ñ", "ß",
    "ؤ", "ק", "ᚠ", "ᜀ", "᠆", "꧁", "˗", "ֿ", "𝄞", "𰻞", "𫝆", "𠮷", "〥", "㍿", "🜁", "🜏", "😀", "👩🏽",
    "🇨🇳", "👨‍👩‍👧", "🧑‍🚀", "☣️", "❤️", "🏳️‍🌈", "🝳", "🄰", "🅰", "㊙", "㉁", "卐", "卍", "〇",
]


def font_identity(font) -> dict:
    """字族名、PostScript 名、字重、倾斜、字号。"""
    name = font.familyName() if font else None
    return {
        "family": name,
        "psname": font.fontName() if font else None,
        "weight": int(AppKit.NSFontManager.sharedFontManager().weightOfFont_(font)) if font else None,
        "italic": bool(AppKit.NSFontManager.sharedFontManager().traitsOfFont_(font) & AppKit.NSItalicFontMask) if font else None,
        "size": font.pointSize() if font else None,
    }


def make_base(spec) -> object:
    postscript, path = spec
    if path:
        data = Foundation.NSData.dataWithContentsOfFile_(path)
        provider = CoreText.CGDataProviderCreateWithCFData(data)
        cg = CoreText.CGFontCreateWithDataProvider(provider)
        return CoreText.CTFontCreateWithGraphicsFont(cg, 98.38, None, None)
    descriptor = CoreText.CTFontDescriptorCreateWithNameAndSize(postscript, 98.38)
    return CoreText.CTFontCreateWithFontDescriptor(descriptor, 98.38, None)


def utf16_len(text: str) -> int:
    return len(text.encode("utf-16-le")) // 2


def covers(font, ch: str) -> bool:
    """这个字体有没有能画出该字的所有字形（0 号字形不算）。CTFont 在 pyobjc 里就是 Objective-C 对象。"""
    if not font:
        return False
    count = utf16_len(ch)
    glyphs = (ctypes.c_uint16 * count)()
    ok = CoreText.CTFontGetGlyphsForCharacters(font, ch, glyphs, count)
    return bool(ok) and all(glyphs)


def find_font_like(ns_base, ch: str):
    """``-[NSFont findFontLike:forString:withRange:inLanguage:]``，Blink 用的就是它。"""
    string = Foundation.NSString.stringWithUTF8String_(ch.encode("utf-8"))
    return AppKit.NSFont.findFontLike_forString_withRange_inLanguage_(ns_base, string, Foundation.NSMakeRange(0, utf16_len(ch)), None)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--out", type=Path, default=MIGRATION / "probes/fallback-ask.json")
    args = ap.parse_args()

    rows = []
    for base_name, spec in BASES.items():
        # CTFont 与 NSFont 是同一种对象（免费桥接），Blink 就是把 CTFont 直接当 NSFont 用。
        ns_base = make_base(spec)
        for ch in CHARS:
            like = find_font_like(ns_base, ch)
            created = CoreText.CTFontCreateForString(ns_base, ch, Foundation.NSMakeRange(0, utf16_len(ch)))
            rows.append({
                "base": base_name,
                "char": ch,
                "codepoint": f"U+{ord(ch[0]):04X}",
                "base_covers": covers(ns_base, ch),
                "findFontLike": font_identity(like),
                "findFontLike_covers": covers(like, ch) if like else False,
                "ctCreateForString": font_identity(created),
                "ct_covers": covers(created, ch),
            })
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(rows, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    same = sum(1 for r in rows if r["findFontLike"]["family"] == r["ctCreateForString"]["family"])
    print(f"写了 {len(rows)} 行到 {args.out}；两条路子选中同一字族的 {same} 行")
    return 0


if __name__ == "__main__":
    sys.exit(main())
