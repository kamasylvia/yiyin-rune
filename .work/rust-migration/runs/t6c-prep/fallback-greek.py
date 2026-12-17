#!/usr/bin/env python3
"""问 CoreText：以 PingFang SC 的常规与粗体为基准，遇到希腊字母时会选哪个字体。

用法（仓库根目录）::

    uv run --with pyobjc-framework-Cocoa --with pyobjc-framework-Quartz --with pyobjc-framework-CoreText \\
        python3 .work/rust-migration/runs/t6c-prep/fallback-greek.py [文本]
"""

from __future__ import annotations

import ctypes
import sys

import CoreText
import Quartz

text = sys.argv[1] if len(sys.argv) > 1 else "κόσμε"


def describe(font, label):
    family = CoreText.CTFontCopyFamilyName(font)
    postscript = CoreText.CTFontCopyPostScriptName(font)
    traits = CoreText.CTFontCopyTraits(font)
    symbolic = traits.get("NSCTFontSymbolicTrait") if "NSCTFontSymbolicTrait" in traits else traits.get(
        CoreText.kCTFontSymbolicTrait)
    weight = traits.get(CoreText.kCTFontWeightTrait)
    bold = bool(symbolic & CoreText.kCTFontBoldTrait) if symbolic is not None else None
    italic = bool(symbolic & CoreText.kCTFontItalicTrait) if symbolic is not None else None
    advance = CoreText.CTFontGetAdvancesForGlyphs(font, CoreText.kCTFontOrientationHorizontal, None, None, 0) if False else None
    print(f"{label:34s} 字族 {family!r}  PostScript {postscript!r}  粗 {bold} 斜 {italic}  字重 {weight}")


for base_name in ("PingFangSC-Regular", "PingFangSC-Semibold"):
    base = CoreText.CTFontCreateWithName(base_name, 100.02, None)
    chosen = CoreText.CTFontCreateForString(base, text, (0, len(text)))
    describe(base, f"基准 {base_name}")
    describe(chosen, "  CTFontCreateForString 选中的")
    family = CoreText.CTFontCopyFamilyName(chosen)
    # 以基准的粗斜与字重向这个字族要一个变体（描述符匹配）。
    base_traits = CoreText.CTFontCopyTraits(base)
    symbolic = 0
    if base_traits.get(CoreText.kCTFontSymbolicTrait, 0) & CoreText.kCTFontBoldTrait:
        symbolic |= CoreText.kCTFontBoldTrait
    if base_traits.get(CoreText.kCTFontSymbolicTrait, 0) & CoreText.kCTFontItalicTrait:
        symbolic |= CoreText.kCTFontItalicTrait
    traits = {CoreText.kCTFontSymbolicTrait: symbolic,
              CoreText.kCTFontWeightTrait: base_traits.get(CoreText.kCTFontWeightTrait, 0.0)}
    attrs = {CoreText.kCTFontFamilyNameAttribute: family, CoreText.kCTFontTraitsAttribute: traits}
    desc = CoreText.CTFontDescriptorCreateWithAttributes(attrs)
    match = CoreText.CTFontDescriptorCreateMatchingFontDescriptor(desc, None)
    if match is not None:
        describe(CoreText.CTFontCreateWithFontDescriptor(match, 100.02, None), "  按字族与粗斜匹配到的变体")
    else:
        print("  按字族与粗斜匹配到的变体：没有")
    # 这个字族里有哪些字面。
    desc_family = CoreText.CTFontDescriptorCreateWithAttributes({CoreText.kCTFontFamilyNameAttribute: family})
    matches = CoreText.CTFontDescriptorCreateMatchingFontDescriptors(desc_family, None) or []
    names = sorted(CoreText.CTFontCopyPostScriptName(CoreText.CTFontCreateWithFontDescriptor(m, 100.02, None)) for m in matches)
    print("  这个字族的字面：", names)
