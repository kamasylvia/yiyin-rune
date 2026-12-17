"""T6b 评审时定位「进程启动后等 3 到 4 秒」的第二个诊断脚本：按平台代码的顺序逐个取 PingFang 的 22 张表并计时。

平台代码（``crates/yiyin-platform/src/macos.rs`` 的 ``FONT_TABLE_TAGS``）对每个字面依次问 CoreText 要 22 张表。
怀疑其中某一张（PingFang 是 CFF 字体，没有 ``glyf``、``loca``、``sbix``）取不到时，CoreText 会去让字体服务
激活这个按需下载的字体资源，阻塞约 4 秒。

用法（新进程）::

    uv run --with pyobjc-framework-CoreText --with pyobjc-framework-Quartz --with pyobjc-framework-Cocoa \
        python3 coretext-tables-timing.py [PostScript 名，缺省 PingFangSC-Regular]
"""

from __future__ import annotations

import sys
import time

import CoreText

TAGS = [
    "head", "hhea", "hmtx", "maxp", "cmap", "glyf", "loca", "CFF ", "GSUB", "GPOS", "GDEF", "trak", "sbix",
    "kern", "kerx", "morx", "mort", "ankr", "feat", "prop", "bsln", "lcar",
]


def main() -> int:
    name = sys.argv[1] if len(sys.argv) > 1 else "PingFangSC-Regular"
    font = CoreText.CTFontCreateWithName(name, 12.0, None)
    print(f"{name}: post_script_name = {CoreText.CTFontCopyPostScriptName(font)}")
    for tag in TAGS:
        code = int.from_bytes(tag.encode("ascii"), "big")
        start = time.perf_counter()
        data = CoreText.CTFontCopyTable(font, code, CoreText.kCTFontTableOptionNoOptions)
        elapsed = time.perf_counter() - start
        size = "无" if data is None else f"{len(data)} 字节"
        flag = "  <-- 慢" if elapsed > 0.2 else ""
        print(f"  {tag:5s} {size:12s} {elapsed:6.3f} 秒{flag}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
