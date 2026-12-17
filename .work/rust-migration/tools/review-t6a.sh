#!/usr/bin/env bash
# T6a 评审用的机械验证：工程门槛、crate 内的文字测量对照测试没有走跳过分支、yiyin-cli measure 的独立对照、改动范围。
# 派遣前要先拍快照：
#   uv run python3 .work/rust-migration/tools/protected-files.py snap .work/rust-migration/runs/T6a-protected-before.txt
#   cp Cargo.toml .work/rust-migration/runs/T6a-Cargo.toml.before
# 结果写到 .work/rust-migration/runs/T6a-measure/review-run.log
set -uo pipefail

REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
MIG="$REPO/.work/rust-migration"
OUT="$MIG/runs/T6a-measure"
LOG="$OUT/review-run.log"
mkdir -p "$OUT"
: > "$LOG"
log() { printf '%s\n' "$*" | tee -a "$LOG"; }

bash "$MIG/tools/gates.sh" "$OUT" "/crates/yiyin-core/src/font/" "/crates/yiyin-core/src/text/" "/crates/yiyin-platform/src/"

log "== crate 内的测量对照测试：单独再跑一遍并显示输出，确认没有走跳过分支 =="
cargo nextest run --all-targets -E 'binary(measure_parity)' --success-output immediate > "$OUT/measure-parity.log" 2>&1
log "MEASURE_PARITY_EXIT=$?"
grep -n "跳过\|比较了\|逐位\|最大差\|Summary\|PASS\|FAIL" "$OUT/measure-parity.log" | tail -12 | tee -a "$LOG"

log "== 独立对照：yiyin-cli measure 对 measureText 黄金表（537 对，system_fallback 标记决定宽度是否按容差）=="
uv run python3 "$MIG/tools/compare-measure.py" --cli "$REPO/target/release/yiyin-cli" --json "$OUT/compare-measure.json" 2>&1 | tee -a "$LOG"
log "COMPARE_MEASURE_EXIT=${PIPESTATUS[0]}"

bash "$MIG/tools/review-tail.sh" "$OUT" T6a tasks/T6a/omp-report.md
