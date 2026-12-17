#!/usr/bin/env bash
# T5 评审用的机械验证：工程门槛、crate 内几何对照测试没有走跳过分支、yiyin-cli layout 的独立对照、改动范围。
# 派遣前要先拍快照：
#   uv run python3 .work/rust-migration/tools/protected-files.py snap .work/rust-migration/runs/T5-protected-before.txt
#   cp Cargo.toml .work/rust-migration/runs/T5-Cargo.toml.before
# 结果写到 .work/rust-migration/runs/T5-geometry/review-run.log
set -uo pipefail

REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
MIG="$REPO/.work/rust-migration"
OUT="$MIG/runs/T5-geometry"
LOG="$OUT/review-run.log"
mkdir -p "$OUT"
: > "$LOG"
log() { printf '%s\n' "$*" | tee -a "$LOG"; }

bash "$MIG/tools/gates.sh" "$OUT" "/crates/yiyin-core/src/geom/"

log "== crate 内的几何对照测试：单独再跑一遍并显示输出，确认没有走跳过分支 =="
cargo nextest run --all-targets -E 'test(geometry_parity)' --success-output immediate > "$OUT/geometry-parity.log" 2>&1
log "GEOMETRY_PARITY_EXIT=$?"
grep -n "跳过\|比较了\|差异\|Summary\|PASS\|FAIL" "$OUT/geometry-parity.log" | tail -12 | tee -a "$LOG"

log "== 独立对照：yiyin-cli layout 对黄金语料全部夹具 =="
uv run python3 "$MIG/tools/compare-geometry.py" --json "$OUT/compare-geometry.json" 2>&1 | tee -a "$LOG"
log "COMPARE_GEOMETRY_EXIT=${PIPESTATUS[0]}"

bash "$MIG/tools/review-tail.sh" "$OUT" T5 tasks/T5/omp-report.md
