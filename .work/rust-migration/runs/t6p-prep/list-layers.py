#!/usr/bin/env python3
"""列出九个用例里的纯文字图层（用例、夹具、图层序号、宽高、各段的文字与字体字号），给别的探针挑图层用。

用法（仓库根目录）::

    uv run --with pillow python3 .work/rust-migration/runs/t6p-prep/list-layers.py [--case default] [--all]
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import sys
from pathlib import Path

from PIL import Image

MIGRATION = Path(__file__).resolve().parents[2]
CASES = ["default", "font-chunfeng", "font-qiantu", "font-fredericka", "font-neoneon",
         "temp-italic-color", "temp-center", "field-sign-custom", "field-iso-red-big"]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--case", default="default")
    parser.add_argument("--all", action="store_true")
    args = parser.parse_args()
    spec = importlib.util.spec_from_file_location("text_raster_fit", MIGRATION / "tools/text-raster-fit.py")
    fit = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(fit)
    reference = fit.load_reference()
    cases = CASES if args.all else [args.case]
    for case in cases:
        for dump in sorted((MIGRATION / "golden-meta" / case / "dump").iterdir()):
            layers = json.loads((dump / "geometry.json").read_text(encoding="utf-8"))["texts"]
            for index, layer in enumerate(layers):
                if any(seg["type"] != "text" for seg in layer["segments"]):
                    continue
                png = MIGRATION / "golden" / case / "dump" / dump.name / f"text_{index}.png"
                if not png.exists():
                    continue
                height = Image.open(png).size[1]
                parts = []
                for seg in layer["segments"]:
                    size = reference.parse_font(seg["font"])[2]
                    parts.append(f"「{seg['value'][:14]}」{size}px [{seg['font']}] @({seg['x']:.2f},{seg['y']:.2f})")
                print(f"{case}/{dump.name}/text_{index} 宽 {layer['w']} 高 {height}：" + "；".join(parts))
    return 0


if __name__ == "__main__":
    sys.exit(main())
