#!/usr/bin/env bash
# compare-measure.py 的自检用的假 CLI：把黄金表原样当成自己的输出，脚本应当判 PASS。
# 用法：fake-cli-golden.sh measure --font-dir <目录> --inputs <文件>
set -euo pipefail
GOLDEN="$(dirname "$0")/../../tasks/T6/measure-golden.json"
jq -c '{out: .out}' "$GOLDEN"
