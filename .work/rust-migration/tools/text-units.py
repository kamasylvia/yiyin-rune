#!/usr/bin/env python3
"""把参考模型的逐段前进宽度与黄金逐位对比，看差值（16.16 单位）和字形数、字号的关系。

用来判断 Chromium 112 的前进宽度在整数公式之外还差什么：差值等于「每个字形固定的量」就是
字距调整（PingFang 有 trak 表），等于「每个被缩放的量差 1」就是缩放公式的取整方式不同。
只列出 ``w`` 取自前进宽度（不是墨迹框向上取整）的文字段，因为只有这些段的 ``w`` 带小数。

用法（仓库根目录）::

    uv run --with uharfbuzz --with fonttools --with numpy --with skia-python python3 tools/text-units.py [--case 用例名]
"""

from __future__ import annotations

import argparse
import collections
import importlib.util
import re
import sys
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
REPO = TOOLS.parents[2]


def load_reference():
    spec = importlib.util.spec_from_file_location("text_reference", TOOLS / "text-reference.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--case")
    ap.add_argument("--golden-root", type=Path, default=REPO / ".work/rust-migration/golden-meta")
    args = ap.parse_args()

    ref = load_reference()
    ref.SIZE_MODE = "f32-trunc"
    files = sorted(args.golden_root.glob("*/dump/*/geometry.json"))
    if args.case:
        files = [f for f in files if f.parents[2].name == args.case]
    result = ref.analyse(ref.Model("skia", embolden="skia"), files)

    rows = [d for d in result["details"]
            if d["type"] == "text" and abs(d["golden"]["w"] - round(d["golden"]["w"])) > 1e-9]
    print(f"w 带小数的文字段 {len(rows)} / {len(result['details'])}")
    by_diff_count: dict[tuple[int, int, str], int] = collections.Counter()
    samples: dict[tuple[int, int, str], tuple] = {}
    for d in rows:
        diff = round((d["golden"]["w"] - d["advance"]) * 65536)
        size = re.search(r"([\d.]+)px", d["font"]).group(1)[:7]
        family = d["font"].split("px ", 1)[1].split(",")[0]
        key = (diff, len(d["value"]), family)
        by_diff_count[key] += 1
        samples.setdefault(key, (d["case"][:16], d["value"][:14], size, round(d["golden"]["w"], 5), round(d["advance"], 5)))
    print("差值（黄金−模型，16.16 单位）、字符数、字体 → 段数；例：用例、文字、字号、黄金 w、模型 w")
    for key, count in sorted(by_diff_count.items()):
        print(f"  diff={key[0]:4d} n={key[1]:2d} {key[2]:18s} ×{count:3d}   例 {samples[key]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
