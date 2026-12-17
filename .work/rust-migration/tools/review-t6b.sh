#!/usr/bin/env bash
# T6b 评审用的机械验证：工程门槛、crate 内的文字几何对照测试没有走跳过分支、yiyin-cli text-geometry 的独立对照、改动范围。
# 派遣前要先拍快照：
#   uv run python3 .work/rust-migration/tools/protected-files.py snap .work/rust-migration/runs/T6b-protected-before.txt
#   cp Cargo.toml .work/rust-migration/runs/T6b-Cargo.toml.before
# 结果写到 .work/rust-migration/runs/T6b-layout/review-run.log
set -uo pipefail

REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
MIG="$REPO/.work/rust-migration"
OUT="$MIG/runs/T6b-layout"
LOG="$OUT/review-run.log"
mkdir -p "$OUT"
: > "$LOG"
log() { printf '%s\n' "$*" | tee -a "$LOG"; }

bash "$MIG/tools/gates.sh" "$OUT" "/crates/yiyin-core/src/text/"

log "== 根 Cargo.toml 与 Cargo.lock（T6b 不许改依赖）=="
diff "$MIG/runs/T6b-Cargo.toml.before" Cargo.toml > "$OUT/root-cargo.diff" 2>&1
log "ROOT_CARGO_DIFF_EXIT=$?（0 相同）"
diff "$MIG/runs/T6b-Cargo.lock.before" Cargo.lock > "$OUT/cargo-lock.diff" 2>&1
log "CARGO_LOCK_DIFF_EXIT=$?（0 相同）"

log "== crate 内的文字几何对照测试：单独再跑一遍并显示输出，确认没有走跳过分支 =="
cargo nextest run --all-targets -E 'test(text_geometry_parity)' --success-output immediate > "$OUT/text-geometry-parity.log" 2>&1
log "TEXT_GEOMETRY_PARITY_EXIT=$?"
grep -n "跳过\|比较了\|全等\|Summary\|PASS\|FAIL" "$OUT/text-geometry-parity.log" | tail -12 | tee -a "$LOG"

log "== 独立对照：yiyin-cli text-geometry 对全部黄金夹具（已知偏差登记表：tasks/T6b/known-deviations.json）=="
# 每个夹具起一个 CLI 进程，而每个进程首次解析 PingFang 要等 2 到 4 秒（GOAL-STATE 的 Q14），全量约 7 到 12 分钟，属预期。
# 登记表只放评审人认定过的差异：多一处、少一处（修好了没销账）都判失败。
uv run python3 "$MIG/tools/compare-text-geometry.py" --known "$MIG/tasks/T6b/known-deviations.json" --json "$OUT/compare-text-geometry.json" 2>&1 | tee -a "$LOG"
log "COMPARE_TEXT_GEOMETRY_EXIT=${PIPESTATUS[0]}"

bash "$MIG/tools/review-tail.sh" "$OUT" T6b tasks/T6b/omp-report.md
