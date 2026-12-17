#!/usr/bin/env bash
# 对评审脚本已经跑出来的 yiyin-cli render-text 输出重新做像素对照，不再跑 CLI。
# 对照工具的判定规则改了之后用它重判，免得为了重判再跑一遍几分钟的 CLI；旧的逐夹具总表改名成 .old-tool 保留。
# 用法：recompare-text.sh <运行记录目录> <已知偏差登记表路径>
#   运行记录目录下要有 rust/<用例>/<夹具>/（yiyin-cli render-text 的 --out 目录）；黄金侧取 golden/<用例>/dump/<夹具>。
# 变量后面紧跟中文或全角符号的一律写成 ${变量}：macOS 自带的 bash 3.2 会把多字节字符的头几个字节并进变量名，
# 在 set -u 下报「unbound variable」。
set -uo pipefail

OUT="${1:?usage: recompare-text.sh <运行记录目录> <登记表路径>}"
KNOWN="${2:?缺已知偏差登记表路径}"
REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
MIG="$REPO/.work/rust-migration"
SUMMARY="$OUT/text-compare.summary"
LOG="$OUT/recompare.log"
cd "$REPO"
: > "$LOG"
log() { printf '%s\n' "$*" | tee -a "$LOG"; }

if [ -s "$SUMMARY" ] && [ ! -e "$SUMMARY.old-tool" ]; then
  mv "$SUMMARY" "$SUMMARY.old-tool"
  log "旧的逐夹具总表改名为 text-compare.summary.old-tool"
fi
: > "$SUMMARY"
total=0
passed=0
for rust_out in "$OUT"/rust/*/*/; do
  case_name="$(basename "$(dirname "$rust_out")")"
  fixture="$(basename "$rust_out")"
  golden_dir="$MIG/golden/${case_name}/dump/${fixture}"
  total=$((total + 1))
  uv run --with pillow --with numpy python3 "$MIG/tools/compare-text-layers.py" \
    "$golden_dir" "$rust_out" --known "$KNOWN" \
    --json "$rust_out/compare.json" > "$rust_out.compare.log" 2>&1
  code=$?
  [ "$code" -eq 0 ] && passed=$((passed + 1))
  printf '%s/%s EXIT=%s %s\n' "$case_name" "$fixture" "$code" "$(tail -1 "$rust_out.compare.log")" >> "$SUMMARY"
done
log "重判：夹具 ${passed}/${total} 通过（逐夹具结果在 ${SUMMARY}）"
grep -v " EXIT=0 RESULT: PASS$" "$SUMMARY" | tee -a "$LOG"
uv run python3 "$MIG/tools/compare-summary.py" text "$OUT" 2>&1 | tee -a "$LOG"
