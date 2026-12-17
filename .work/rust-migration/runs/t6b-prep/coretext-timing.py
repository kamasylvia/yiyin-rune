"""T6b 评审时用来定位「进程启动后等 3 到 4 秒」的诊断脚本：在新进程里给 CoreText 调用逐个计时。

现象：release 版 ``yiyin-cli text-geometry`` 单次 3.4 到 4.0 秒，CPU 时间为零，连没有图层的夹具也一样，
所以等待发生在 ``FontBook::load`` 经 CoreText 取系统 PingFang 的那一步。

用法（每个模式各起一个新进程）::

    uv run --with pyobjc-framework-CoreText --with pyobjc-framework-Quartz --with pyobjc-framework-Cocoa \
        python3 coretext-timing.py table-first|url-twice|url-path
"""

from __future__ import annotations

import sys
import time

import CoreText
import Quartz

NAME = "PingFangSC-Regular"


def timed(label, fn):
    start = time.perf_counter()
    result = fn()
    print(f"{label:52s} {time.perf_counter() - start:6.3f} 秒")
    return result


def copy_table(font, tag_name):
    # CTFontCopyTable 的 tag 参数是四字符代码打包成的大端整数。
    code = int.from_bytes(tag_name.encode("ascii"), "big")
    return CoreText.CTFontCopyTable(font, code, CoreText.kCTFontTableOptionNoOptions)


def font_url(descriptor):
    return CoreText.CTFontDescriptorCopyAttribute(descriptor, CoreText.kCTFontURLAttribute)


def main() -> int:
    mode = sys.argv[1]
    descriptor = CoreText.CTFontDescriptorCreateWithNameAndSize(NAME, 100.0)
    if mode == "table-first":
        font = CoreText.CTFontCreateWithName(NAME, 100.0, None)
        timed("CTFontCopyTable(head)，第一次", lambda: copy_table(font, "head"))
        timed("CTFontCopyTable(hmtx)，第二次", lambda: copy_table(font, "hmtx"))
        timed("PingFang 的 kCTFontURLAttribute", lambda: font_url(descriptor))
    elif mode == "url-twice":
        timed("PingFang 的 kCTFontURLAttribute，第一次", lambda: font_url(descriptor))
        timed("PingFang 的 kCTFontURLAttribute，第二次", lambda: font_url(descriptor))
        font = CoreText.CTFontCreateWithName(NAME, 100.0, None)
        timed("CTFontCopyTable(head)，取过地址之后", lambda: copy_table(font, "head"))
    elif mode == "url-path":
        url = font_url(descriptor)
        print("PingFang 的文件地址：", url.path() if url is not None else None)
        for name in ("Helvetica", "HiraginoSansGB-W3", "Menlo-Regular", "TimesNewRomanPSMT"):
            other = CoreText.CTFontDescriptorCreateWithNameAndSize(name, 12.0)
            timed(f"{name} 的 kCTFontURLAttribute", lambda other=other: font_url(other))
    else:
        print(__doc__)
        return 2
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
