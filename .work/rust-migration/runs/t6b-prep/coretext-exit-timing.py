"""T6b 评审时定位「进程启动后等 3 到 4 秒」的第三个诊断脚本：等待到底发生在导入时、调用时还是退出时。

前两个脚本里每个 CoreText 调用本身都只花 0.001 秒，可整个进程要 3 秒多，所以怀疑等待在进程退出阶段
（CoreText 在进程退出时向字体服务做同步收尾）。这个脚本在三个时刻打印时间，并提供 ``os._exit`` 直接退出的对照。

用法（新进程）::

    uv run --with pyobjc-framework-CoreText --with pyobjc-framework-Quartz --with pyobjc-framework-Cocoa \
        python3 coretext-exit-timing.py [table|url|skip-atexit]

- ``table``：只调 ``CTFontCopyTable``，正常退出；
- ``url``：调 ``kCTFontURLAttribute``（已知第一次约 4 秒），正常退出；
- ``skip-atexit``：同 ``table``，但用 ``os._exit`` 跳过退出处理直接结束。
"""

from __future__ import annotations

import atexit
import os
import sys
import time

START = time.time()


def stamp(label: str) -> None:
    print(f"{label:34s} 距进程开始 {time.time() - START:6.3f} 秒   时间戳 {time.time():.3f}", flush=True)


def main() -> int:
    mode = sys.argv[1] if len(sys.argv) > 1 else "table"
    stamp("解释器启动完成")
    import CoreText

    stamp("import CoreText 完成")
    font = CoreText.CTFontCreateWithName("PingFangSC-Regular", 12.0, None)
    stamp("CTFontCreateWithName 完成")
    if mode == "url":
        descriptor = CoreText.CTFontDescriptorCreateWithNameAndSize("PingFangSC-Regular", 100.0)
        CoreText.CTFontDescriptorCopyAttribute(descriptor, CoreText.kCTFontURLAttribute)
        stamp("取 kCTFontURLAttribute 完成")
    else:
        code = int.from_bytes(b"head", "big")
        CoreText.CTFontCopyTable(font, code, CoreText.kCTFontTableOptionNoOptions)
        stamp("CTFontCopyTable 完成")
    atexit.register(lambda: stamp("atexit：开始退出处理"))
    stamp("main 结束")
    if mode == "skip-atexit":
        os._exit(0)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
