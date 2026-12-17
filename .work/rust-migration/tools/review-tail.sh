#!/usr/bin/env bash
# 各任务评审共用的收尾检查：改动范围、根 Cargo.toml 差异、报告与产物是否在盘上、行数上限、生产代码里的 unwrap/expect。
# 用法：review-tail.sh <运行记录目录> <任务编号> [<产物相对路径，相对 .work/rust-migration>...]
# 依赖派遣前拍的两份快照：runs/<任务编号>-protected-before.txt 与 runs/<任务编号>-Cargo.toml.before。
# 结果追加到 <运行记录目录>/review-run.log，不因单项异常而中止，由评审人看日志。
set -uo pipefail

OUT="${1:?usage: review-tail.sh <运行记录目录> <任务编号> [产物路径...]}"
TASK_ID="${2:?缺少任务编号}"
shift 2
TOOLS_DIR="$(cd "$(dirname "$0")" && pwd)"
REPO="$(cd "$TOOLS_DIR/../../.." && pwd)"
MIG="$REPO/.work/rust-migration"
LOG="$OUT/review-run.log"
cd "$REPO"
log() { printf '%s\n' "$*" | tee -a "$LOG"; }

log "== 改动范围 =="
uv run python3 "$TOOLS_DIR/protected-files.py" check "$MIG/runs/$TASK_ID-protected-before.txt" 2>&1 | tee -a "$LOG"
log "PROTECTED_EXIT=${PIPESTATUS[0]}"
log "-- 根 Cargo.toml 相对派遣前的差异（0 相同，1 有差异，2 找不到快照）--"
diff "$MIG/runs/$TASK_ID-Cargo.toml.before" Cargo.toml 2>&1 | tee -a "$LOG"
log "ROOT_CARGO_DIFF_EXIT=${PIPESTATUS[0]}"
git status --short | tee -a "$LOG"

log "== 报告与产物是否在盘上 =="
for f in "$@"; do
  if [ -f "$MIG/$f" ]; then
    log "HAVE $f ($(wc -l < "$MIG/$f" | tr -d ' ') 行)"
  else
    log "MISSING $f"
  fi
done

log "== 行数上限 =="
find crates -name '*.rs' -exec wc -l {} + | sort -rn | head -8 | tee -a "$LOG"
log "== 生产代码里的 unwrap / expect（供人工辨认，doctest 里的算合法）=="
grep -rn '\.unwrap()\|\.expect(' crates/*/src --include='*.rs' | grep -v ':[0-9]*:\s*///' | cut -c1-140 | tee -a "$LOG"
log "REVIEW_DONE"
