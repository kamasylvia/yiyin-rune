#!/usr/bin/env python3
"""从 ``cargo llvm-cov … --json`` 导出的 cov.json 里列出指定文件没执行到的区域（分支或区域计数为 0）的行列。

用法（仓库根目录）::

    uv run python3 .work/rust-migration/runs/t6c2-review/uncovered.py .work/rust-migration/runs/T6c2-raster/cov.json macos_pingfang.rs macos.rs
"""

from __future__ import annotations

import json
import sys
from pathlib import Path


def main() -> int:
    data = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
    wanted = sys.argv[2:]
    for entry in data["data"]:
        for file in entry.get("files", []):
            name = file["filename"]
            if not any(name.endswith(wanted) for wanted in wanted):
                continue
            missing = []
            for segment in file.get("segments", []):
                line, column, count, has_count, is_region_entry, is_branch_region = segment[:6]
                if has_count and count == 0 and is_region_entry:
                    missing.append((line, column, "分支" if is_branch_region else "区域"))
            # 同一行同一类型只留一条。
            seen, rows = set(), []
            for line, column, kind in sorted(missing):
                if (line, kind) in seen:
                    continue
                seen.add((line, kind))
                rows.append(f"{line}:{column}（{kind}）")
            print(f"== {name}")
            print("   没执行到的：" + ("，".join(rows) if rows else "无"))
    return 0


if __name__ == "__main__":
    sys.exit(main())
