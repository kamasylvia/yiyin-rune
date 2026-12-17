#!/usr/bin/env bash
# compare-text-geometry.py 的自检用的假 CLI：把黄金转储的第一个段的 x 改动末位（应当记成「近似」）、最后一个图层的高度加 1
# （应当判失败），从第二个夹具起少输出第一个段的（应当判失败）。
# 用法：fake-text-cli-broken.sh text-geometry --geometry <文件> ...
set -euo pipefail
GEOMETRY=""
while [ "$#" -gt 0 ]; do
  if [ "$1" = "--geometry" ]; then GEOMETRY="$2"; break; fi
  shift
done
[ -n "$GEOMETRY" ] || { echo "没有 --geometry" >&2; exit 2; }
STAMP="$(dirname "$0")/broken-stamp"
if [ -e "$STAMP" ]; then MODE=2; else MODE=1; touch "$STAMP"; fi
if [ "$MODE" = 1 ]; then
  jq -c '{texts: [.texts[]? | .segments |= map(.src |= ((. // "") | split("/") | last))]
          | (if length > 0 then .[0].segments[0].x += 1e-12 else . end)
          | (if length > 0 then .[-1].h += 1 else . end)}' "$GEOMETRY"
else
  jq -c '{texts: [.texts[]? | .segments |= (map(.src |= ((. // "") | split("/") | last)) | .[1:])]}' "$GEOMETRY"
fi
