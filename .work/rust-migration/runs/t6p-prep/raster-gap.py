#!/usr/bin/env python3
"""纯 Rust 字形掩码的差距拆解：不做 hinting 的路径填充，离黄金差在哪几步。

复用 ``tools/text-raster-fit.py``（参考模型的字形位置 + skia-python 的无 hinting 路径填充，得到线性的覆盖率），
在它的输出上逐级加东西，每一级都对黄金 ``text_N.png`` 的 alpha 打分：

- ``线性``：覆盖率直接当 alpha（纯路径填充的原样）；
- ``+色调曲线``：按 CoreGraphics 的流程换算——通道值 ``c = 255 − 覆盖率``，每通道线性化
  ``(c × c + 128) / 255``，再取亮度 ``(54r + 183g + 19b) >> 8``（Skia 在 macOS 上就是这样把 CoreGraphics 的
  RGB 掩码转成 A8 的）。这一步只是查表，纯 Rust 照抄公式；
- ``+纵向对齐``（实验）：把覆盖率图按行做一个简化的纵向 hint 近似，看剩下的差距里有多少来自纵向 hinting。

用法（仓库根目录）::

    uv run --with uharfbuzz --with fonttools --with numpy --with skia-python --with pillow python3 \\
        .work/rust-migration/runs/t6p-prep/raster-gap.py [--cases a,b] [--verbose]
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

MIGRATION = Path(__file__).resolve().parents[2]
GOLDEN = MIGRATION / "golden"
GOLDEN_META = MIGRATION / "golden-meta"
BOLD_CASES = {"font-chunfeng", "font-qiantu", "font-fredericka", "font-neoneon"}
DEFAULT_CASES = ["default", "font-chunfeng", "font-qiantu", "font-fredericka", "font-neoneon",
                 "temp-italic-color", "temp-center", "field-sign-custom", "field-iso-red-big"]


def load_fit():
    spec = importlib.util.spec_from_file_location("text_raster_fit", MIGRATION / "tools/text-raster-fit.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def linear_table() -> np.ndarray:
    c = np.arange(256, dtype=np.int64)
    return ((c * c + 128) // 255).astype(np.int64)


def tone(coverage: np.ndarray) -> np.ndarray:
    """线性覆盖率（0 到 255）→ 按 CoreGraphics 的线性化与亮度公式得到 alpha。三个通道取同一个值。"""
    lin = linear_table()
    return (255 - lin[255 - coverage.astype(np.int64)]).astype(np.uint8)


def score(a: np.ndarray, b: np.ndarray) -> dict:
    mask_a, mask_b = a >= 128, b >= 128
    union = int((mask_a | mask_b).sum())
    iou = float((mask_a & mask_b).sum() / union) if union else 1.0
    diff = np.abs(a.astype(np.int32) - b.astype(np.int32))
    return {"iou": iou, "mad": float(diff.mean()), "max": int(diff.max())}


def summarize(rows: list[dict]) -> str:
    ious = sorted(r["iou"] for r in rows)
    return (f"交并比 min {ious[0]:.4f} 中位 {ious[len(ious) // 2]:.4f} 最高 {ious[-1]:.4f}；"
            f"平均差 max {max(r['mad'] for r in rows):.3f}；最大差 max {max(r['max'] for r in rows)}；"
            f"全同 {sum(1 for r in rows if r['max'] == 0)}/{len(rows)}")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--cases", default=",".join(DEFAULT_CASES))
    parser.add_argument("--verbose", action="store_true")
    args = parser.parse_args()
    fit = load_fit()
    reference = fit.load_reference()
    model = reference.Model("skia", "skia")
    setting = {"round_y": True}
    rows: dict[str, dict[str, list[dict]]] = {"常规": {}, "合成粗体": {}}
    for case in args.cases.split(","):
        for dump in sorted((GOLDEN_META / case / "dump").iterdir()):
            layers = json.loads((dump / "geometry.json").read_text(encoding="utf-8"))["texts"]
            for index, layer in enumerate(layers):
                if any(seg["type"] != "text" for seg in layer["segments"]):
                    continue
                png = GOLDEN / case / "dump" / dump.name / f"text_{index}.png"
                if not png.exists():
                    continue
                golden = np.asarray(Image.open(png).convert("RGBA"))[..., 3]
                linear = fit.render(reference, model, layer, layer["w"], golden.shape[0], setting)[..., 3]
                kind = "合成粗体" if case in BOLD_CASES else "常规"
                variants = {"线性": linear, "+色调曲线": tone(linear)}
                if args.verbose:
                    print(f"{case}/{dump.name}/text_{index} [{kind}] " + " | ".join(
                        f"{name} {score(v, golden)}" for name, v in variants.items()))
                for name, image in variants.items():
                    rows[kind].setdefault(name, []).append(score(image, golden))
    for kind, variants in rows.items():
        for name, result in variants.items():
            print(f"[{kind}] {name:10s} {summarize(result)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
