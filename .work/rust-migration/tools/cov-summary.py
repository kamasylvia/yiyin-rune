#!/usr/bin/env python3
"""汇总 cargo llvm-cov 的 JSON：列出路径含给定片段的源文件覆盖率与合计。

用法::

    uv run python3 cov-summary.py <cov.json> [<路径片段>...]

路径片段用来圈定范围，例如 ``/crates/yiyin-core/src/`` 或 ``/crates/yiyin-core/src/exif/``；
每个片段输出一张按文件的表和一个合计。最后总是打印整个 workspace 的合计。
退出码恒为 0，是否达标由评审人看数字。
"""

from __future__ import annotations

import json
import sys
from pathlib import Path


def main() -> int:
    if len(sys.argv) < 2:
        print(__doc__, file=sys.stderr)
        return 2
    path = Path(sys.argv[1])
    if not path.exists():
        print(f"COV_JSON_MISSING {path}")
        return 0
    data = json.loads(path.read_text(encoding="utf-8"))["data"][0]
    files = data["files"]
    for needle in sys.argv[2:]:
        hit = count = 0
        print(f"== {needle} ==")
        for entry in sorted((f for f in files if needle in f["filename"]), key=lambda f: f["filename"]):
            summary = entry["summary"]
            hit += summary["branches"]["covered"]
            count += summary["branches"]["count"]
            print("  %-40s 分支 %4d/%-4d  行 %4d/%-4d" % (
                entry["filename"].split(needle)[-1],
                summary["branches"]["covered"], summary["branches"]["count"],
                summary["lines"]["covered"], summary["lines"]["count"]))
        print("TOTAL %s 分支 %d/%d = %.2f%%" % (needle, hit, count, 100.0 * hit / max(count, 1)))
    totals = data["totals"]
    print("WORKSPACE branches %.2f%% lines %.2f%% functions %.2f%%" % (
        totals["branches"]["percent"], totals["lines"]["percent"], totals["functions"]["percent"]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
