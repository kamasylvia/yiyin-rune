#!/usr/bin/env python3
"""把 omp 会话目录里的 ``changes.jsonl`` 压成一行一条的清单（时间、工具、类型、路径、改动位置、改动规模），
用来对照任务书的文件清单审计 omp 改了什么。只打印摘要，不打印改动内容；``--show <序号>`` 才打印那一条的正文。

用法（仓库根目录）::

    uv run python3 .work/rust-migration/runs/t6c2-review/list-changes.py <会话目录> [--show N] [--path 关键字]
"""

from __future__ import annotations

import argparse
import json
import sys
from datetime import datetime
from pathlib import Path


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("session_dir")
    parser.add_argument("--show", type=int, default=None)
    parser.add_argument("--limit", type=int, default=6000)
    parser.add_argument("--path", default="")
    parser.add_argument("--tool", default="")
    args = parser.parse_args()
    path = Path(args.session_dir) / "changes.jsonl"
    rows = []
    for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), start=1):
        if not line.strip():
            continue
        try:
            rows.append((number, json.loads(line)))
        except json.JSONDecodeError as error:
            print(f"第 {number} 行不是合法 JSON：{error}")
    print(f"共 {len(rows)} 条；时间 {clock(rows[0][1].get('at'))} 到 {clock(rows[-1][1].get('at'))}")
    counts: dict[str, int] = {}
    for number, row in rows:
        counts[row.get("type", "?")] = counts.get(row.get("type", "?"), 0) + 1
    print("按类型：" + "，".join(f"{key} {value}" for key, value in sorted(counts.items())))
    if args.show is not None:
        row = rows[args.show - 1][1]
        print(json.dumps(row, ensure_ascii=False, indent=2)[:args.limit])
        return 0
    for number, row in rows:
        target = str(row.get("path", ""))
        if args.path and args.path not in target:
            continue
        if args.tool and args.tool not in str(row.get("tool", "")):
            continue
        edit = row.get("edit") or {}
        position = ""
        if isinstance(edit, dict):
            position = " ".join(f"{key}={edit.get(key)}" for key in ("start", "end", "at", "line") if edit.get(key) is not None)
        text = json.dumps(row, ensure_ascii=False)
        print(f"{number:3d} {clock(row.get('at'))} {str(row.get('type', '')):8s} {str(row.get('tool', '')):8s} "
              f"{target.replace('/Volumes/UNITEK/Documents/Development/yiyin/', '')} [{position}] 整条 {len(text)} 字")
    return 0


def clock(value) -> str:
    """毫秒时间戳转成本地的时:分:秒；转不了就原样打印。"""
    try:
        return datetime.fromtimestamp(int(value) / 1000).strftime("%H:%M:%S")
    except (TypeError, ValueError, OSError):
        return str(value)


if __name__ == "__main__":
    sys.exit(main())
