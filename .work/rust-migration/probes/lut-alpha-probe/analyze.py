#!/usr/bin/env python3
"""``lut-alpha-probe`` 的分析：带透明度的文字颜色选哪张预混合查表，图层的 alpha 等于「查表后的掩码 × 多少」。

原始掩码按 ``tools/cg-raster-probe2.py`` 算一次（与不透明颜色共用）。对每个用例，在八张表与 0 到 255 的
alpha 字节里找让「round(table[raw] × alpha / 255)」与黄金 alpha 逐像素完全一致的那一组。

用法（仓库根目录，先跑探针）::

    uv run --with pyobjc-framework-Cocoa --with pyobjc-framework-Quartz --with pyobjc-framework-CoreText \\
        --with uharfbuzz --with fonttools --with numpy --with skia-python --with pillow python3 \\
        .work/rust-migration/probes/lut-alpha-probe/analyze.py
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
    tables = [np.array(probe.preblend_table(s3(k)), dtype=np.int32) for k in range(8)]
    print("序号  填充色 / globalAlpha           查到的表号  alpha字节  精确匹配率  次优表号(匹配率)")
    for case in draws["cases"]:
        golden = np.asarray(Image.open(OUT / f"c{case['index']}.png").convert("RGBA"))[..., 3].astype(np.int32)
        best = []
        for k, table in enumerate(tables):
            mapped = table[ours8]
            # alpha 字节：用掩码最亮处的比值估一个初值，再在 ±3 内逐个试。
            bright = mapped >= 200
            guess = int(round(float(np.median(golden[bright])))) if bright.any() else 255
            for alpha_byte in range(max(0, guess - 3), min(255, guess + 3) + 1):
                expected = (mapped * alpha_byte + 127) // 255
                exact = float((expected == golden).mean())
                best.append((exact, k, alpha_byte))
        best.sort(reverse=True)
        exact, k, alpha_byte = best[0]
        runner_up = next(((e, kk) for e, kk, _ in best if kk != k), (0.0, -1))
        color = f"{case['color']} / {case['alpha']}"
        print(f"{case['index']:4d}  {color:30s}  {k:9d}  {alpha_byte:9d}  {exact:10.6f}  {runner_up[1]}({runner_up[0]:.4f})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
