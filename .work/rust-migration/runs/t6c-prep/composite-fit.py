#!/usr/bin/env python3
"""文字图层的合成公式拟合：每个字形的掩码先按自己那段的文字颜色查预混合表，再按绘制顺序逐个合成到图层上。
比较三种合成的写法在 8 位整数上的差别，并统计与黄金逐像素相同的图层数。

- ``lowp``：Skia 低精度管线的 src-over，``min(255, src + ((dst · (256 − src)) >> 8))``；
- ``round``：``src + ((dst · (255 − src) + 127) // 255)``（四舍五入的 255 基数）；
- ``float``：浮点 src-over 后取整。

预混合表的档号按文字颜色取：这里用黄金语料实测的对应关系（``FITTED``）。

用法（仓库根目录）::

    uv run --with pyobjc-framework-Cocoa --with pyobjc-framework-Quartz --with pyobjc-framework-CoreText \\
        --with uharfbuzz --with fonttools --with numpy --with skia-python --with pillow python3 \\
        .work/rust-migration/runs/t6c-prep/composite-fit.py
"""

from __future__ import annotations

import importlib.util
import json
from pathlib import Path

import numpy as np
from PIL import Image

MIGRATION = Path(__file__).resolve().parents[2]
FITTED = {"#fff": 3, "#000": 0, "#ffcc00": 3, "#ff0000": 0}
CASES = "default font-chunfeng font-qiantu font-fredericka font-neoneon temp-italic-color temp-center field-sign-custom field-iso-red-big".split()


def load(name: str):
    spec = importlib.util.spec_from_file_location(name, MIGRATION / "tools" / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def composite(canvas: np.ndarray, mask: np.ndarray, mode: str) -> None:
    if mode == "lowp":
        canvas[:] = np.minimum(255, mask + ((canvas * (256 - mask)) >> 8))
    elif mode == "round":
        canvas[:] = mask + ((canvas * (255 - mask) + 127) // 255)
    else:
        canvas[:] = np.rint(mask + canvas * (1.0 - mask / 255.0)).astype(np.int64)


def main() -> int:
    probe = load("cg-raster-probe2")
    reference = probe.load("text-reference")
    reference.SIZE_MODE = "f32-trunc"
    fit = probe.load("text-raster-fit")
    model = reference.Model("skia", "skia")
    setting = {"smooth": True, "linear": True, "quant": "floor", "shift": 0.125, "skew": 0.25, "ctx": "exact"}
    tables = {k: np.array(probe.preblend_table((k << 5) | (k << 2) | (k >> 1)), dtype=np.int64) for k in range(8)}
    stats = {mode: {"exact": 0, "diff": 0, "iou_min": 1.0} for mode in ("lowp", "round", "float")}
    layers_done = skipped = 0
    cache: dict = {}
    for case in CASES:
        for dump in sorted((MIGRATION / "golden-meta" / case / "dump").iterdir()):
            layers = json.loads((dump / "geometry.json").read_text(encoding="utf-8"))["texts"]
            for index, layer in enumerate(layers):
                png = MIGRATION / "golden" / case / "dump" / dump.name / f"text_{index}.png"
                if not png.exists():
                    continue
                segments = [seg for seg in layer["segments"] if seg["type"] == "text"]
                # 只画纯文字图层；合成粗体（内置字族的粗体）这里不画，PingFang 的粗体是真字面，照画。
                if len(segments) != len(layer["segments"]) or not segments or any(
                        reference.parse_font(seg["font"])[0] and reference.parse_font(seg["font"])[3][0] != "PingFang SC"
                        for seg in segments):
                    skipped += 1
                    continue
                golden = np.asarray(Image.open(png).convert("RGBA"))[..., 3]
                canvases = {mode: np.zeros(golden.shape, dtype=np.int64) for mode in stats}
                for seg in layer["segments"]:
                    if seg["type"] != "text" or seg["color"] not in FITTED:
                        continue
                    table = tables[FITTED[seg["color"]]]
                    size = reference.parse_font(seg["font"])[2]
                    for face, synthetic, skew, glyphs in fit.glyph_runs(reference, model, seg["font"], seg["value"]):
                        if not glyphs or synthetic:
                            continue
                        skew_value = setting["skew"] if skew else 0.0
                        for gid, pen_x in glyphs:
                            bx, subx = probe.phase(seg["x"] + float(pen_x), setting)
                            by, suby = probe.baseline(seg["y"])
                            key = (face.name, size, gid, subx, suby, skew_value)
                            if key not in cache:
                                cache[key] = probe.glyph_mask(probe.make_font(face, size), gid, subx, suby, skew_value, setting)
                            item = cache[key]
                            if item is None:
                                continue
                            mask, left, top = item
                            x0, y0 = bx + left, by + top
                            x1, y1 = min(golden.shape[1], x0 + mask.shape[1]), min(golden.shape[0], y0 + mask.shape[0])
                            if x1 <= x0 or y1 <= y0:
                                continue
                            luma = np.rint(mask[:y1 - y0, :x1 - x0] * 255.0).astype(np.int64)
                            src = table[luma]
                            for mode in stats:
                                composite(canvases[mode][max(0, y0):y1, max(0, x0):x1], src[max(0, -y0):, max(0, -x0):], mode)
                layers_done += 1
                for mode, canvas in canvases.items():
                    diff = np.abs(canvas - golden)
                    stats[mode]["exact"] += int((diff == 0).all())
                    stats[mode]["diff"] += int((diff > 0).sum())
                    inter = int(((canvas >= 128) & (golden >= 128)).sum())
                    union = int(((canvas >= 128) | (golden >= 128)).sum())
                    stats[mode]["iou_min"] = min(stats[mode]["iou_min"], inter / union if union else 1.0)
    print(f"PingFang 纯文字图层 {layers_done} 层（另有 {skipped} 层带图标或合成粗体，没画）")
    for mode, row in stats.items():
        print(f"  {mode:6s}：全同 {row['exact']:3d} 层，有差像素合计 {row['diff']:6d}，交并比最低 {row['iou_min']:.4f}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
