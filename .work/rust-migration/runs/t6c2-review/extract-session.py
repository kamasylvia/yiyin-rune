#!/usr/bin/env python3
"""从 omp 会话的主记录（.jsonl）里把含某个关键字的长文本块抽出来存成文件，用来核对 omp 读到的原文与它写出的内容。

每条记录是一个 JSON 对象，工具的输入与输出都是嵌套里的字符串。这里递归遍历，凡是长度不小于
``--min-len`` 且含关键字的字符串，就按「序号_记录内路径.txt」存到输出目录，并打印一行清单。

用法（仓库根目录）::

    uv run python3 .work/rust-migration/runs/t6c2-review/extract-session.py <主记录.jsonl> <输出目录> <关键字> [--min-len 2000]
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path


def walk(value, path: str, found: list[tuple[str, str]]):
    if isinstance(value, str):
        found.append((path, value))
    elif isinstance(value, dict):
        for key, item in value.items():
            walk(item, f"{path}.{key}", found)
    elif isinstance(value, list):
        for index, item in enumerate(value):
            walk(item, f"{path}[{index}]", found)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("session")
    parser.add_argument("out_dir")
    parser.add_argument("needle")
    parser.add_argument("--min-len", type=int, default=2000)
    args = parser.parse_args()
    out = Path(args.out_dir)
    out.mkdir(parents=True, exist_ok=True)
    number = 0
    for line_number, line in enumerate(Path(args.session).read_text(encoding="utf-8").splitlines(), start=1):
        if args.needle not in line:
            continue
        try:
            record = json.loads(line)
        except json.JSONDecodeError:
            continue
        found: list[tuple[str, str]] = []
        walk(record, f"L{line_number}", found)
        for path, text in found:
            if len(text) < args.min_len or args.needle not in text:
                continue
            number += 1
            target = out / f"{number:02d}_{line_number}.txt"
            target.write_text(f"# {path}\n# {len(text)} 字\n\n{text}\n", encoding="utf-8")
            first = text.splitlines()[0][:100] if text else ""
            print(f"{target.name}  {path}  {len(text)} 字  首行：{first}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
