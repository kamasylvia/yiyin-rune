#!/usr/bin/env python3
"""``lut-probe`` 的分析：先按 Skia 的 macOS 流程（``tools/cg-raster-probe2.py``）算出四行字未查表的原始掩码，
再对每种颜色的图层拟合「原始值 → 黄金值」的经验映射，与 Skia 的八张预混合查表（``SkTMaskGamma_build_correcting_lut``，
对比度 0、sRGB）逐张比，找出逐项一致的那一张，从而得出文字颜色到表号的规则。

用法（仓库根目录，先跑探针）::

    node_modules/.bin/electron .work/rust-migration/probes/lut-probe
    uv run --with pyobjc-framework-Cocoa --with pyobjc-framework-Quartz --with pyobjc-framework-CoreText \\
        --with uharfbuzz --with fonttools --with numpy --with skia-python --with pillow python3 \\
        .work/rust-migration/probes/lut-probe/analyze.py
"""

from __future__ import annotations

import importlib.util
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

PROBE = Path(__file__).resolve().parent
MIGRATION = PROBE.parents[1]


def load(name: str):
    spec = importlib.util.spec_from_file_location(name, MIGRATION / "tools" / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def main() -> int:
    # 第一个参数是输出子目录（缺省 out，即第一批 35 种颜色；留出验证用 out2）。
    out = PROBE / (sys.argv[1] if len(sys.argv) > 1 else "out")
    probe = load("cg-raster-probe2")
    reference = probe.load("text-reference")
    reference.SIZE_MODE = "f32-trunc"
    fit = probe.load("text-raster-fit")
    model = reference.Model("skia", "skia")
    setting = {"smooth": True, "linear": True, "quant": "floor", "shift": 0.125, "skew": 0.25, "ctx": "exact"}
    draws = json.loads((out / "draws.json").read_text(encoding="utf-8"))
    layer = {"segments": draws["draws"]}
    ours8 = probe.to_u8(probe.render(reference, fit, model, layer, draws["width"], draws["height"], setting))
    tables = {k: probe.preblend_table((k << 5) | (k << 2) | (k >> 1)) for k in range(8)}
    rows = []
    for png in sorted(out.glob("*.png")):
        color = "#" + png.stem
        r, g, b = (int(color[i:i + 2], 16) for i in (1, 3, 5))
        lum = (r * 54 + g * 183 + b * 19) >> 8
        golden = np.asarray(Image.open(png).convert("RGBA"))[..., 3]
        mapping = {}
        for value in range(256):
            selected = golden[ours8 == value]
            if selected.size >= 3:
                values, counts = np.unique(selected, return_counts=True)
                mapping[value] = int(values[counts.argmax()])
        deviations = {k: max(abs(table[value] - target) for value, target in mapping.items()) for k, table in tables.items()}
        best = min(deviations, key=deviations.get)
        rows.append({"color": color, "rgb": [r, g, b], "lum": lum, "index": best, "deviation": deviations[best],
                     "exact": deviations[best] == 0, "samples": sum(1 for _ in mapping)})
    print("颜色      亮度  公式档(lum>>5)  lum>>6   (r+3g)>>8  最优表号  最大偏差  取值数")
    mismatch = 0
    for row in rows:
        guess = (row["rgb"][0] + 3 * row["rgb"][1]) >> 8
        mismatch += guess != row["index"]
        print(f"{row['color']}  {row['lum']:4d}  {row['lum'] >> 5:10d}  {row['lum'] >> 6:6d}  {guess:9d}  "
              f"{row['index']:8d}  {row['deviation']:8d}  {row['samples']:6d}")
    print(f"共 {len(rows)} 种颜色；表号不是逐项偏差 0 的有 {sum(1 for r in rows if not r['exact'])} 种；"
          f"与 (r + 3g) >> 8 不符的有 {mismatch} 种")
    (out / "result.json").write_text(json.dumps({"chromium": draws["chromium"], "rows": rows}, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
