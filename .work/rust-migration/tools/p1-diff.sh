#!/usr/bin/env bash
# P1 对照：逐个单元先 rust-anything build 再 rust-anything diff。
# rust-anything diff 在 .node 产物比 crate 源码旧时会拒绝比较，所以必须先 build。
# 用法：p1-diff.sh <记录目录> [<单元>...]；不给单元时跑 rust/ 下所有带 cases.jsonl 的桥接 crate。
# 日志：<记录目录>/build-<单元>.log、diff-<单元>.log，结论行追加到 <记录目录>/review-run.log。
# 一个单元一个单元地构建：每个桥接 crate 有自己的 target 目录，并行会在内存紧张的机器上互相拖累。
set -uo pipefail

OUT="${1:?usage: p1-diff.sh <记录目录> [单元...]}"
shift
TOOLS_DIR="$(cd "$(dirname "$0")" && pwd)"
REPO="$(cd "$TOOLS_DIR/../../.." && pwd)"
mkdir -p "$OUT"
# 记录目录统一成绝对路径：之后脚本会 cd 到仓库根，相对路径会落错地方。
OUT="$(cd "$OUT" && pwd)"
LOG="$OUT/review-run.log"
cd "$REPO"
log() { printf '%s\n' "$*" | tee -a "$LOG"; }

# 录了用例但桥接 crate 里还是占位实现的单元。它们的 diff 必然全错，不算回退；
# 原因与去向记在 GOAL-STATE.md 的教训索引里。移植之后从这里删掉。
UNPORTED=(date-rs)

units=()
if [ "$#" -gt 0 ]; then
  units=("$@")
else
  for dir in rust/*-rs; do
    [ -f "$dir/cases.jsonl" ] && units+=("$(basename "$dir")")
  done
fi
if [ "${#units[@]}" -eq 0 ]; then
  log "P1_DIFF 没有可对照的单元"
  exit 1
fi

failed=0
for crate in "${units[@]}"; do
  if [ ! -f "rust/$crate/cases.jsonl" ]; then
    log "DIFF_$crate SKIPPED（没有 cases.jsonl）"
    continue
  fi
  if [[ " ${UNPORTED[*]} " == *" $crate "* ]]; then
    log "DIFF_$crate SKIPPED（桥接 crate 里还是占位实现，见 GOAL-STATE.md）"
    continue
  fi
  rust-anything build "rust/$crate" > "$OUT/build-$crate.log" 2>&1
  build_code=$?
  rust-anything diff "rust/$crate" > "$OUT/diff-$crate.log" 2>&1
  diff_code=$?
  [ "$diff_code" -eq 0 ] || failed=$((failed + 1))
  log "DIFF_$crate BUILD_EXIT=$build_code EXIT=$diff_code $(grep -m1 -E 'cases match|error:' "$OUT/diff-$crate.log" | cut -c1-120)"
done
ported=$(( ${#units[@]} ))
for crate in "${UNPORTED[@]}"; do
  [[ " ${units[*]} " == *" $crate "* ]] && ported=$(( ported - 1 ))
done
log "P1_DIFF $(( ported - failed ))/$ported 个已移植单元通过"
exit "$failed"
