#!/usr/bin/env bash
# T6 评审用的机械验证：工程门槛、九个用例全部夹具的文字图层对照、改动范围。
# 派遣前要先拍快照：
#   uv run python3 .work/rust-migration/tools/protected-files.py snap .work/rust-migration/runs/T6-protected-before.txt
#   cp Cargo.toml .work/rust-migration/runs/T6-Cargo.toml.before
# 结果写到 .work/rust-migration/runs/T6-text/review-run.log，逐夹具的 Rust 输出在同目录 rust/ 下。
set -uo pipefail

REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
MIG="$REPO/.work/rust-migration"
OUT="$MIG/runs/T6-text"
LOG="$OUT/review-run.log"
mkdir -p "$OUT"
: > "$LOG"
log() { printf '%s\n' "$*" | tee -a "$LOG"; }

bash "$MIG/tools/gates.sh" "$OUT" "/crates/yiyin-core/src/text/" "/crates/yiyin-core/src/font/" "/crates/yiyin-core/src/render/"

log "== 九个用例的全部夹具：yiyin-cli render-text 之后逐夹具对照 =="
CLI="$REPO/target/release/yiyin-cli"
CASES="default font-chunfeng font-qiantu font-fredericka font-neoneon temp-italic-color temp-center field-sign-custom field-iso-red-big"
SUMMARY="$OUT/text-compare.summary"
: > "$SUMMARY"
total=0
passed=0
for case in $CASES; do
  if [ ! -d "$MIG/golden-meta/$case/dump" ]; then
    log "CASE_MISSING $case"
    continue
  fi
  for gmeta in "$MIG/golden-meta/$case"/dump/*/; do
    fixture="$(basename "$gmeta")"
    rust_out="$OUT/rust/$case/$fixture"
    mkdir -p "$(dirname "$rust_out")"
    total=$((total + 1))
    if ! "$CLI" render-text --golden "$MIG/golden-meta/$case" --fixture "$fixture" --out "$rust_out" > "$rust_out.log" 2>&1; then
      printf '%s/%s CLI_FAIL %s\n' "$case" "$fixture" "$(tail -1 "$rust_out.log" | cut -c1-160)" >> "$SUMMARY"
      continue
    fi
    uv run --with pillow --with numpy python3 "$MIG/tools/compare-text-layers.py" \
      "$MIG/golden/$case/dump/$fixture" "$rust_out" --json "$rust_out/compare.json" > "$rust_out.compare.log" 2>&1
    code=$?
    [ "$code" -eq 0 ] && passed=$((passed + 1))
    printf '%s/%s EXIT=%s %s\n' "$case" "$fixture" "$code" "$(tail -1 "$rust_out.compare.log")" >> "$SUMMARY"
  done
done
log "TEXT_COMPARE 夹具 ${passed}/${total} 通过（逐夹具结果在 ${SUMMARY}）"
grep -v " EXIT=0 RESULT: PASS$" "$SUMMARY" | tee -a "$LOG"
uv run python3 "$MIG/tools/compare-summary.py" text "$OUT" 2>&1 | tee -a "$LOG"

bash "$MIG/tools/review-tail.sh" "$OUT" T6 tasks/T6/omp-report.md
