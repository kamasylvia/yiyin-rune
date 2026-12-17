#!/usr/bin/env python3
"""T3 验收第 4 条：`yiyin-cli config default` 的输出与遗留默认配置逐字节比较。

遗留的默认配置取黄金语料 ``default`` 用例的 ``effective-config.json``（任务配置为空，所以它就是主进程的默认值）。
里面六个路径字段是运行机器上的绝对路径，两边都替换成占位串再比。

用法::

    uv run python3 check-default-config.py <CLI 输出文件> [--golden <effective-config.json>]

退出码：逐字节一致 0，否则 1。
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

MIGRATION_DIR = Path(__file__).resolve().parent.parent
TOP_LEVEL = (("dir", "<dir>"), ("output", "<output>"), ("cacheDir", "<cacheDir>"), ("staticDir", "<staticDir>"))
FONT_LEVEL = (("path", "<font.path>"), ("dir", "<font.dir>"))


def replace_value(line: str, key: str, placeholder: str) -> str:
    """若这一行是 `"key": "…"` 形式的路径字段，把值换成占位串；其余字节（缩进、逗号）原样保留。"""
    stripped = line.lstrip(" ")
    prefix = f'"{key}": '
    if not stripped.startswith(prefix):
        return line
    value = stripped[len(prefix):]
    if not value.startswith('"'):
        return line
    trailing = "," if value.endswith(",") else ""
    indent = " " * (len(line) - len(stripped))
    return f"{indent}{prefix}{json.dumps(placeholder)}{trailing}"


def normalize(text: str) -> str:
    """把路径字段换成占位串。顶层键缩进两格，`font` 下的键缩进四格，按缩进区分同名的 `dir`。

    只改那几行的值：缩进、键序、数值写法都要原样参与比较，所以不重新序列化。
    """
    lines = []
    for line in text.splitlines():
        indent = len(line) - len(line.lstrip(" "))
        if indent == 2:
            for key, placeholder in TOP_LEVEL:
                line = replace_value(line, key, placeholder)
        elif indent == 4:
            for key, placeholder in FONT_LEVEL:
                line = replace_value(line, key, placeholder)
        lines.append(line)
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("cli_output", type=Path)
    parser.add_argument("--golden", type=Path, default=MIGRATION_DIR / "golden" / "default" / "effective-config.json")
    args = parser.parse_args()

    golden_text = args.golden.read_text(encoding="utf-8")
    cli_text = args.cli_output.read_text(encoding="utf-8")
    json.loads(golden_text)
    json.loads(cli_text)
    golden_norm = normalize(golden_text).rstrip("\n")
    cli_norm = normalize(cli_text).rstrip("\n")

    if golden_norm == cli_norm:
        print("一致：CLI 输出与遗留默认配置逐字节相同（路径字段按占位串比较）")
        return 0
    print("不一致。第一处差异：")
    golden_lines, cli_lines = golden_norm.splitlines(), cli_norm.splitlines()
    for index, (a, b) in enumerate(zip(golden_lines, cli_lines), start=1):
        if a != b:
            print(f"  第 {index} 行\n    遗留: {a}\n    CLI:  {b}")
            break
    else:
        print(f"  行数不同：遗留 {len(golden_lines)} 行，CLI {len(cli_lines)} 行")
    return 1


if __name__ == "__main__":
    sys.exit(main())
