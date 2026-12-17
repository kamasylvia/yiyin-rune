#!/usr/bin/env python3
"""``lut-alpha-probe`` 的第二步：表号已知（只看 RGB），这里只定「查表后的掩码 × alpha」的舍入式子。

对每个用例按选档规则算出掩码，再比较几种舍入写法与黄金 alpha 逐像素相同的比例。

用法同 ``analyze.py``（先跑探针与 ``analyze.py``）。
"""

from __future__ import annotations

import importlib.util
import json
from pathlib import Path

import numpy as np
from PIL import Image

PROBE = Path(__file__).resolve().parent
MIGRATION = PROBE.parents[1]
OUT = PROBE / "out"


def load(name: str):
    spec = importlib.util.spec_from_file_location(name, MIGRATION / "tools" / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def s3(k: int) -> int:
    return (k << 5) | (k << 2) | (k >> 1)


def table_index(r: int, g: int, b: int) -> int:
    lum = (54 * s3(r >> 6) + 183 * s3(g >> 6) + 19 * s3(b >> 6)) >> 8
    return lum >> 5


def parse_color(color: str) -> tuple[int, int, int, int]:
    if color.startswith("#"):
        digits = color[1:]
        return int(digits[0:2], 16), int(digits[2:4], 16), int(digits[4:6], 16), 255
    head, rest = color.split("(", 1)
    parts = [float(part) for part in rest.rstrip(")").split(",")]
    if head == "rgba":
        return int(parts[0]), int(parts[1]), int(parts[2]), int(round(parts[3] * 255))
    raise ValueError(color)


def main() -> int:
    probe = load("cg-raster-probe2")
    reference = probe.load("text-reference")
    reference.SIZE_MODE = "f32-trunc"
    fit = probe.load("text-raster-fit")
    model = reference.Model("skia", "skia")
    setting = {"smooth": True, "linear": True, "quant": "floor", "shift": 0.125, "skew": 0.25, "ctx": "exact"}
    draws = json.loads((OUT / "draws.json").read_text(encoding="utf-8"))
    layer = {"segments": draws["draws"]}
    ours8 = probe.to_u8(probe.render(reference, fit, model, layer, draws["width"], draws["height"], setting))
    formulas = {
        "(x*a+127)//255": lambda x, a: (x * a + 127) // 255,
        "(x*a+128)//255": lambda x, a: (x * a + 128) // 255,
        "((x*a+128)*257)>>16": lambda x, a: ((x * a + 128) * 257) >> 16,
        "(x*a)>>8": lambda x, a: (x * a) >> 8,
        "round(x*a/255)": lambda x, a: np.floor(x * a / 255.0 + 0.5).astype(np.int32),
        "(x*a*257)>>16": lambda x, a: (x * a * 257) >> 16,
    }
    totals = {name: [0, 0] for name in formulas}
    worst = 0
    worst_hist: dict[int, int] = {}
    for case in draws["cases"]:
        r, g, b, alpha = parse_color(case["color"])
        alpha = int(round(alpha * case["alpha"]))
        table = np.array(probe.preblend_table(s3(table_index(r, g, b))), dtype=np.int64)
        mask = table[ours8]
        golden = np.asarray(Image.open(OUT / f"c{case['index']}.png").convert("RGBA"))[..., 3].astype(np.int64)
        gaps = np.abs((mask * alpha + 127) // 255 - golden)
        worst = max(worst, int(gaps.max()))
        for gap, count in zip(*np.unique(gaps, return_counts=True)):
            worst_hist[int(gap)] = worst_hist.get(int(gap), 0) + int(count)
        line = [f"{case['color']:24s} a={alpha:3d} 表号 {table_index(r, g, b)}"]
        for name, formula in formulas.items():
            expected = formula(mask, alpha)
            exact = int((expected == golden).sum())
            totals[name][0] += exact
            totals[name][1] += golden.size
            line.append(f"{name}={exact / golden.size:.4f}")
        print("  ".join(line))
    print("合计：")
    for name, (exact, total) in totals.items():
        print(f"  {name:22s} {exact / total:.6f}")
    print(f"(x*a+127)//255 与黄金的差：最大 {worst}；差的分布 {sorted(worst_hist.items())}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
