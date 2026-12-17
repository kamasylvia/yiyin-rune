"""Q14 探针：按字体文件数据建 PingFang 的 CoreText 字体，能不能避开第一次 ``CTFontCreateWithName`` 的 2 到 4 秒等待。

每个进程对一个新客户端都要先激活按需下载的字体资源，等待发生在进程里第一次 ``CTFontCreateWithName("PingFangSC-Regular")``
（见 ``coretext-exit-timing.py``）。如果从 ``PingFang.ttc`` 的文件字节直接建字体不触发这次激活，产品的启动卡顿就有了一条
不改字体查找规则的路。本脚本每个模式都要在**新进程**里跑：

    uv run --with pyobjc-framework-CoreText --with pyobjc-framework-Quartz --with pyobjc-framework-Cocoa \\
        --with numpy python3 q14-data-font-timing.py <模式>

模式：

- ``by-name``：``CTFontCreateWithName``，作对照；
- ``cg``：``CGDataProviderCreateWithCFData`` → ``CGFontCreateWithDataProvider`` → ``CTFontCreateWithGraphicsFont``；
- ``descriptor``：``CTFontManagerCreateFontDescriptorsFromData`` 按 PostScript 名挑出 ``PingFangSC-Regular``，
  再 ``CTFontCreateWithFontDescriptor``；
- ``data-then-name``：先走 ``descriptor``，再 ``CTFontCreateWithName``，看激活是不是只付一次；
- ``file-url``：``CTFontManagerCreateFontDescriptorsFromURL``（不自己读字节）。

每个模式最后都对同一组字形成立一份摘要：字形号、前进宽度、边界框、按参考流程画出的字形掩码，合起来算一个 sha256。
各模式的摘要相同，就说明建出来的是同一个字面、画出来的是同一张图。
"""

from __future__ import annotations

import glob
import hashlib
import math
import sys
import time

import numpy as np

START = time.time()
SAMPLE = "中1/125ISOmm f/24.00℃"
SIZES = (22.022, 12.5, 48.0)


def stamp(label: str) -> None:
    print(f"{label:40s} 距进程开始 {time.time() - START:6.3f} 秒", flush=True)


def digest(font, quartz, core_text) -> str:
    """同一组字形在几种字号下的字形号、前进宽度、边界框与掩码，合成一个摘要。"""
    space = quartz.CGColorSpaceCreateDeviceRGB()
    info = quartz.kCGBitmapByteOrder32Host | quartz.kCGImageAlphaNoneSkipFirst
    parts: list[str] = []
    for size in SIZES:
        sized = core_text.CTFontCreateCopyWithAttributes(font, size, None, None)
        # pyobjc 的字符缓冲区参数要传 unicode 字符串（长度即个数），不是整数的列表。
        glyphs_result = core_text.CTFontGetGlyphsForCharacters(sized, SAMPLE, None, len(SAMPLE))
        glyphs = list(glyphs_result[-1]) if isinstance(glyphs_result, tuple) else list(glyphs_result)
        advances_result = core_text.CTFontGetAdvancesForGlyphs(sized, core_text.kCTFontOrientationHorizontal, glyphs, None, len(glyphs))
        advances = advances_result[-1] if isinstance(advances_result, tuple) else advances_result
        for gid, advance in zip(glyphs, advances):
            rect_result = core_text.CTFontGetBoundingRectsForGlyphs(sized, core_text.kCTFontOrientationHorizontal, [gid], None, 1)
            rect = rect_result[0] if isinstance(rect_result, tuple) else rect_result
            for subx in (0.0, 0.25):
                mask = mask_of(sized, gid, subx, space, info, quartz, core_text)
                parts.append(repr((size, gid, advance, rect.origin.x, rect.origin.y, rect.size.width, rect.size.height, subx))
                            + ("" if mask is None else mask))
    return hashlib.sha256("\n".join(parts).encode("utf-8")).hexdigest()[:16]


def mask_of(font, gid: int, subx: float, space, info, quartz, core_text):
    """按参考流程（Skia m112 的做法）画一个字形的掩码；没有墨迹返回 None。"""
    result = core_text.CTFontGetBoundingRectsForGlyphs(font, core_text.kCTFontOrientationHorizontal, [gid], None, 1)
    rect = result[0] if isinstance(result, tuple) else result
    rx, ry, rw, rh = rect.origin.x, rect.origin.y, rect.size.width, rect.size.height
    if rw == 0 or rh == 0:
        return None
    x, y = rx, -ry - rh
    left_i, top_i = math.floor(x), math.floor(y)
    right_i, bottom_i = math.ceil(x + rw + subx), math.ceil(y + rh)
    left, top = left_i - 1, top_i - 1
    width, height = right_i - left_i + 2, bottom_i - top_i + 2
    context = quartz.CGBitmapContextCreate(None, width, height, 8, width * 4, space, info)
    quartz.CGContextSetRGBFillColor(context, 1.0, 1.0, 1.0, 1.0)
    quartz.CGContextFillRect(context, quartz.CGRectMake(0, 0, width, height))
    quartz.CGContextSetAllowsFontSubpixelQuantization(context, False)
    quartz.CGContextSetShouldSubpixelQuantizeFonts(context, False)
    quartz.CGContextSetAllowsFontSubpixelPositioning(context, True)
    quartz.CGContextSetShouldSubpixelPositionFonts(context, True)
    quartz.CGContextSetTextDrawingMode(context, quartz.kCGTextFill)
    quartz.CGContextSetGrayFillColor(context, 0.0, 1.0)
    quartz.CGContextSetShouldAntialias(context, True)
    quartz.CGContextSetShouldSmoothFonts(context, True)
    quartz.CGContextSetTextMatrix(context, quartz.CGAffineTransformMake(1.0, 0.0, 0.0, 1.0, 0.0, 0.0))
    point = quartz.CGPointMake(-left + subx, top + height)
    core_text.CTFontDrawGlyphs(font, [gid], [point], 1, context)
    image = quartz.CGBitmapContextCreateImage(context)
    # pyobjc 的 CFData 直接 bytes() 得到的不是字节串，按参考脚本的做法经 numpy 取字节。
    raw = np.frombuffer(bytes(quartz.CGDataProviderCopyData(quartz.CGImageGetDataProvider(image))), dtype=np.uint8)
    return raw.tobytes().hex()


def main() -> int:
    mode = sys.argv[1] if len(sys.argv) > 1 else "by-name"
    stamp("解释器启动完成")
    import Cocoa
    import CoreFoundation
    import CoreText
    import Quartz

    stamp("import 完成")
    size = 22.022
    source = "unknown"
    if mode == "by-name":
        font = CoreText.CTFontCreateWithName("PingFangSC-Regular", size, None)
        stamp("CTFontCreateWithName 完成")
        source = "name"
    elif mode in ("cg", "descriptor", "data-then-name", "file-url"):
        candidates = sorted(glob.glob("/System/Library/AssetsV2/com_apple_MobileAsset_Font8/*/AssetData/PingFang.ttc"))
        if not candidates:
            print("找不到 PingFang.ttc", file=sys.stderr)
            return 2
        path = candidates[0]
        print(f"字体文件：{path}")
        url = Cocoa.NSURL.fileURLWithPath_(path)
        data = None
        if mode != "file-url":
            with open(path, "rb") as handle:
                payload = handle.read()
            stamp(f"读入 {len(payload)} 字节")
            data = CoreFoundation.CFDataCreate(None, payload, len(payload))
        if mode == "cg":
            provider = Quartz.CGDataProviderCreateWithCFData(data)
            cg_font = Quartz.CGFontCreateWithDataProvider(provider)
            stamp("CGFontCreateWithDataProvider 完成")
            font = CoreText.CTFontCreateWithGraphicsFont(cg_font, size, None, None)
            stamp("CTFontCreateWithGraphicsFont 完成")
            source = "data"
        else:
            if mode == "file-url":
                descriptors = CoreText.CTFontManagerCreateFontDescriptorsFromURL(url)
                stamp("CTFontManagerCreateFontDescriptorsFromURL 完成")
            else:
                descriptors = CoreText.CTFontManagerCreateFontDescriptorsFromData(data)
                stamp("CTFontManagerCreateFontDescriptorsFromData 完成")
            chosen = None
            for descriptor in descriptors:
                name = CoreText.CTFontDescriptorCopyAttribute(descriptor, CoreText.kCTFontNameAttribute)
                if str(name) == "PingFangSC-Regular":
                    chosen = descriptor
            if chosen is None:
                print("数据里没有 PingFangSC-Regular", file=sys.stderr)
                return 2
            font = CoreText.CTFontCreateWithFontDescriptor(chosen, size, None)
            stamp("CTFontCreateWithFontDescriptor 完成")
            source = "data" if mode == "descriptor" else "url"
            if mode == "data-then-name":
                CoreText.CTFontCreateWithName("PingFangSC-Regular", size, None)
                stamp("随后再 CTFontCreateWithName 完成")
    else:
        print(f"未知模式：{mode}", file=sys.stderr)
        return 2

    stamp("摘要开始")
    summary = digest(font, Quartz, CoreText)
    stamp("摘要完成")
    print(f"[{mode}] 来路 {source}；PostScript 名 {CoreText.CTFontCopyPostScriptName(font)}，"
          f"族名 {CoreText.CTFontCopyFamilyName(font)}；摘要 {summary}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
