#!/usr/bin/env bash
# T4 评审用的机械验证：工程门槛、夹具 EXIF 对照、矩阵图的遗留转储与对照、改动范围。
# 派遣前要先拍快照：
#   uv run python3 .work/rust-migration/tools/protected-files.py snap .work/rust-migration/runs/T4-protected-before.txt
#   cp Cargo.toml .work/rust-migration/runs/T4-Cargo.toml.before
# 结果写到 .work/rust-migration/runs/T4-exif/review-run.log
set -uo pipefail

REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
MIG="$REPO/.work/rust-migration"
OUT="$MIG/runs/T4-exif"
LOG="$OUT/review-run.log"
mkdir -p "$OUT"
: > "$LOG"
log() { printf '%s\n' "$*" | tee -a "$LOG"; }

bash "$MIG/tools/gates.sh" "$OUT" "/crates/yiyin-core/src/exif/"

log "== 12 张夹具的 EXIF 对照（Rust 侧用 release 构建）=="
uv run python3 "$MIG/tools/compare-exif.py" --golden "$MIG/golden/default" --images "$MIG/fixtures" --json "$OUT/compare-fixtures.json" 2>&1 | tee -a "$LOG"
log "COMPARE_FIXTURES_EXIT=${PIPESTATUS[0]}"

log "== 矩阵图：先跑遗留 harness，再对照 =="
MATRIX="$MIG/tasks/T4/matrix"
if [ -d "$MATRIX" ]; then
  if [ -d "$REPO/dist-electron" ]; then
    uv run python3 "$MIG/tools/run-legacy-job.py" --images "$MATRIX" --out "$OUT/legacy-matrix" 2>&1 | tee -a "$LOG"
    log "LEGACY_MATRIX_EXIT=${PIPESTATUS[0]}"
    uv run python3 "$MIG/tools/compare-exif.py" --golden "$OUT/legacy-matrix" --images "$MATRIX" --json "$OUT/compare-matrix.json" 2>&1 | tee -a "$LOG"
    log "COMPARE_MATRIX_EXIT=${PIPESTATUS[0]}"
  else
    log "LEGACY_MATRIX_SKIPPED（dist-electron 不存在，先 yarn build）"
  fi
else
  log "MATRIX_MISSING（$MATRIX 不存在）"
fi

bash "$MIG/tools/review-tail.sh" "$OUT" T4 \
  tasks/T4/omp-report.md tasks/T4/exiftool-reference.md tasks/T4/matrix/manifest.json
