#!/usr/bin/env python3
"""生成 ``lut-probe`` 留出验证用的颜色清单 ``colors-v2.json``。

第一批 35 种颜色给出候选规则「表号 = (r + 3g) >> 8」。第二批专挑候选规则会分叉的地方：

- 灰阶在 64、128、192 三个阈值附近逐个取值；
- 纯绿在候选规则的阈值 86、171 附近逐个取值（若改用「亮度右移 6 位」，阈值会在别处）；
- 同样的红或绿，配上 0 与 255 两种蓝成对出现，看蓝色参不参与；
- 纯红 255 配一点点绿：候选规则说只要 1 份绿就跨过阈值，别的加权式子不会这么陡；
- 随机颜色（固定种子），防止清单只挑了「对候选规则有利」的点。

用法（仓库根目录）::

    uv run python3 .work/rust-migration/probes/lut-probe/make-colors.py
"""

from __future__ import annotations

import json
import random
from pathlib import Path

PROBE = Path(__file__).resolve().parent


def hex_color(r: int, g: int, b: int) -> str:
    return f"#{r:02x}{g:02x}{b:02x}"


def main() -> int:
    colors: list[str] = []

    def add(r: int, g: int, b: int) -> None:
        color = hex_color(r, g, b)
        if color not in colors:
            colors.append(color)

    for center in (64, 128, 192):
        for v in range(center - 4, center + 5):
            add(v, v, v)
    for center in (86, 171):
        for v in range(center - 6, center + 7):
            add(0, v, 0)
    for v in (96, 128, 160, 192, 224, 255):
        add(v, 0, 0)
        add(v, 0, 255)
    for v in (64, 96, 128, 160, 192, 224, 255):
        add(0, v, 0)
        add(0, v, 255)
    for v in range(82, 94):
        add(0, v, 255)
    for g in (0, 1, 2, 4, 8, 16, 32, 64):
        add(255, g, 0)
    for r in (250, 251, 252, 253, 254, 255):
        add(r, 0, 0)
        add(r, 0, 255)
    for b in (0, 32, 64, 96, 128, 160, 192, 224, 255):
        add(255, 85, b)
        add(0, 170, b)
    rng = random.Random(20261217)
    for _ in range(80):
        add(rng.randrange(256), rng.randrange(256), rng.randrange(256))

    target = PROBE / "colors-v2.json"
    target.write_text(json.dumps(colors) + "\n", encoding="utf-8")
    print(f"写入 {len(colors)} 种颜色到 {target.name}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
