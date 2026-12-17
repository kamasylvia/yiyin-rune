"""对比两个框架渲染的六行字体：有没有彩色边（LCD 亚像素抗锯齿）、每个行带的着墨量、着墨范围。

只读，不写任何东西。用法：
    uv run --with pillow --with numpy python3 <本脚本> <框架名=compare-1x.png> [<框架名=compare-1x.png> ...]

取 (500, 440) 起、宽 376、每 26 像素一个行带的区域。黑字白底时：
- 灰阶抗锯齿的边缘像素三个通道相等；LCD 亚像素抗锯齿的边缘像素通道差明显。统计「非白像素里
  通道差超过 12 的占比」；
- 着墨量 = 行带里 255 减去像素亮度之和 / (255 × 行带面积)，可粗略反映笔画的粗细；
- 着墨范围 = 行带里非白像素的外接框（左、上、宽、高）。
"""

from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
from PIL import Image

LEFT, TOP, WIDTH, ROW_HEIGHT, ROWS = 500, 440, 376, 26, 6
TEXTS = ["默认 16", "PingFang SC 16", "春风楷 16", "Fredericka 16", "Menlo 16", "默认 28"]


def main() -> int:
    if len(sys.argv) < 2:
        print(__doc__)
        return 2
    frames = []
    for item in sys.argv[1:]:
        name, _, path = item.partition("=")
        with Image.open(path) as image:
            frames.append((name, np.asarray(image.convert("RGB"), dtype=np.int32)))

    print("| 行 | 文本 | " + " | ".join(f"{name} 彩边占比 | {name} 着墨量 | {name} 着墨范围" for name, _ in frames) + " |")
    print("|---|---|" + "---:|---:|---|" * len(frames))
    for row in range(ROWS):
        cells = []
        for _, image in frames:
            band = image[TOP + row * ROW_HEIGHT : TOP + (row + 1) * ROW_HEIGHT, LEFT : LEFT + WIDTH, :]
            luminance = band.mean(axis=2)
            ink = luminance < 250
            if ink.any():
                channel_spread = band.max(axis=2) - band.min(axis=2)
                colored = float((channel_spread[ink] > 12).mean()) * 100.0
                density = float((255.0 - luminance).sum() / (255.0 * band[:, :, 0].size)) * 100.0
                ys, xs = np.nonzero(ink)
                box = f"左 {int(xs.min())} 上 {int(ys.min())} 宽 {int(xs.max() - xs.min() + 1)} 高 {int(ys.max() - ys.min() + 1)}"
            else:
                colored, density, box = float("nan"), 0.0, "没有着墨"
            cells.append(f"{colored:.1f}% | {density:.2f}% | {box}")
        print(f"| {row + 1} | {TEXTS[row]} | " + " | ".join(cells) + " |")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
