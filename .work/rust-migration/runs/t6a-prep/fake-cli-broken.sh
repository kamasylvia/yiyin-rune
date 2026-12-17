#!/usr/bin/env bash
# compare-measure.py 的自检用的假 CLI：把黄金表的第一个宽度改动末位、最后一个墨迹框偏 0.02，
# 脚本应当判 FAIL 并把这两对列出来。用法：fake-cli-broken.sh measure --font-dir <目录> --inputs <文件>
set -euo pipefail
GOLDEN="$(dirname "$0")/../../tasks/T6/measure-golden.json"
jq -c '{out: (.out | .[0].width += 0.001 | .[-1].right += 0.02)}' "$GOLDEN"
