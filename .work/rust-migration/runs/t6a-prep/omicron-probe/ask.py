#!/usr/bin/env python3
"""问 AppKit：Blink 缺字回退用的私有接口 ``-[NSFont findFontLike:forString:withRange:inLanguage:]`` 给 ``ό`` 选的是哪个字族，
再按基准的粗斜与字重向该字族要变体；同时给出这个字面的 ``ό`` 在 100.02 像素下的前进宽度与墨迹框，与 Chromium 实测对照。

用法（仓库根目录）::

    uv run --with pyobjc-framework-Cocoa --with pyobjc-framework-Quartz --with pyobjc-framework-CoreText \\
        python3 .work/rust-migration/runs/t6a-prep/omicron-probe/ask.py [字符]
"""

from __future__ import annotations

import ctypes
import sys

import AppKit
import CoreText
import Foundation
import objc

objc.registerMetaDataForSelector(
    b"NSFont", b"findFontLike:forString:withRange:inLanguage:",
    {"arguments": {2: {"type": b"@"}, 3: {"type": b"@"}, 4: {"type": b"{_NSRange=QQ}"}, 5: {"type": b"@"}},
     "retval": {"type": b"@"}})

SIZE = 100.02
MANAGER = AppKit.NSFontManager.sharedFontManager()


def describe(font, label: str) -> None:
    if font is None:
        print(f"{label:38s} 没有结果")
        return
    print(f"{label:38s} 字族 {font.familyName()!r:28s} PostScript {font.fontName()!r:36s} 字重 {MANAGER.weightOfFont_(font)!s:>22}"
          f"  斜 {bool(MANAGER.traitsOfFont_(font) & AppKit.NSItalicFontMask)}")


def metrics(font, ch: str) -> str:
    """这个字面的 ``ch`` 在 SIZE 下的前进宽度与墨迹框（x 向右为正，y 向上为正）。"""
    units = ch.encode("utf-16-le")
    chars = (ctypes.c_uint16 * (len(units) // 2)).from_buffer_copy(units)
    glyphs = (ctypes.c_uint16 * (len(units) // 2))()
    if not CoreText.CTFontGetGlyphsForCharacters(font, chars, glyphs, len(units) // 2):
        return "没有字形"
    font = CoreText.CTFontCreateWithFontDescriptor(CoreText.CTFontCopyFontDescriptor(font), SIZE, None)
    advance = CoreText.CTFontGetAdvancesForGlyphs(font, CoreText.kCTFontOrientationHorizontal, glyphs, None, 1)
    rects = CoreText.CTFontGetBoundingRectsForGlyphs(font, CoreText.kCTFontOrientationHorizontal, glyphs, None, 1)
    rect = rects[0] if isinstance(rects, tuple) else rects
    return (f"字形 {glyphs[0]:5d} 前进宽度 {advance:.6f} 墨迹 x {rect.origin.x:.4f}..{rect.origin.x + rect.size.width:.4f}"
            f"  y {rect.origin.y:.4f}..{rect.origin.y + rect.size.height:.4f}")


def main() -> int:
    ch = sys.argv[1] if len(sys.argv) > 1 else "ό"
    text = Foundation.NSString.stringWithUTF8String_(ch.encode("utf-8"))
    for bold in (False, True):
        base_name = "PingFangSC-Semibold" if bold else "PingFangSC-Regular"
        base = CoreText.CTFontCreateWithName(base_name, SIZE, None)
        print(f"== 基准 {base_name}（{'粗体' if bold else '常规'}）")
        like = AppKit.NSFont.findFontLike_forString_withRange_inLanguage_(base, text, Foundation.NSMakeRange(0, 1), None)
        describe(like, "findFontLike 选中的")
        created = CoreText.CTFontCreateForString(base, ch, Foundation.NSMakeRange(0, 1))
        describe(created, "CTFontCreateForString 选中的")
        for label, font in (("findFontLike", like), ("CTFontCreateForString", created)):
            if font is None:
                continue
            family = font.familyName()
            traits = MANAGER.traitsOfFont_(base)
            weight = MANAGER.weightOfFont_(base)
            variant = MANAGER.fontWithFamily_traits_weight_size_(family, traits, weight, SIZE)
            describe(variant, f"  以基准的粗斜字重要变体（{label}）")
            print(f"  Chromium 回退实测：{'粗体' if bold else '常规'} 前进宽度 {'60.011993' if bold else '?'}"
                  f" 墨迹 x 4.0008..95.9192 y -1.4003..72.2144")
            for name, item in (("findFontLike 选中的", like), ("变体", variant), ("CTFontCreateForString 选中的", created)):
                if item is not None:
                    print(f"  {name:30s} {metrics(item, ch)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
