#!/usr/bin/env bash
# compare-text-geometry.py 的自检用的假 CLI：把黄金转储的 texts 原样当成自己的输出（src 只留文件名），脚本应当判 PASS。
# 用法：fake-text-cli-golden.sh text-geometry --geometry <文件> ...
set -euo pipefail
GEOMETRY=""
while [ "$#" -gt 0 ]; do
  if [ "$1" = "--geometry" ]; then GEOMETRY="$2"; break; fi
  shift
done
[ -n "$GEOMETRY" ] || { echo "没有 --geometry" >&2; exit 2; }
jq -c '{texts: [.texts[]? | .segments |= map(.src |= ((. // "") | split("/") | last))]}' "$GEOMETRY"
