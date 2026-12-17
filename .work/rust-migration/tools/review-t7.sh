#!/usr/bin/env bash
# T7 评审用的机械验证：工程门槛、十三个用例各两张夹具的逐层对照（含编码器单独评）、改动范围。
# 派遣前要先拍快照：
#   uv run python3 .work/rust-migration/tools/protected-files.py snap .work/rust-migration/runs/T7-protected-before.txt
#   cp Cargo.toml .work/rust-migration/runs/T7-Cargo.toml.before
# 结果写到 .work/rust-migration/runs/T7-render/review-run.log，逐夹具的 Rust 输出在同目录 rust/ 下。
set -uo pipefail

REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
MIG="$REPO/.work/rust-migration"
OUT="$MIG/runs/T7-render"
LOG="$OUT/review-run.log"
mkdir -p "$OUT"
: > "$LOG"
log() { printf '%s\n' "$*" | tee -a "$LOG"; }

bash "$MIG/tools/gates.sh" "$OUT" "/crates/yiyin-core/src/codec/" "/crates/yiyin-core/src/render/"

log "== 十三个用例 × 两张夹具：yiyin-cli render-steps、encode 之后逐层对照 =="
CLI="$REPO/target/release/yiyin-cli"
CASES="default solid-white solid-dark blur-1 blur-50 blur-150 radius-off radius-25 shadow-off shadow-0 shadow-20 combo-a combo-b"
FIXTURES="sony_a7m4_square dji_fc3582_small_dark3"
SUMMARY="$OUT/steps-compare.summary"
: > "$SUMMARY"
total=0
passed=0

compare_steps() { # compare_steps <用例> <夹具> <Rust 输出目录> [额外参数...]
  uv run --with pillow --with numpy python3 "$MIG/tools/compare-render-steps.py" \
    "$MIG/golden/$1" "$2" "$3" "${@:4}" --json "$3/compare.json" > "$3.compare.log" 2>&1
}

for case in $CASES; do
  cfg="$MIG/golden-meta/$case/effective-config.json"
  if [ ! -f "$cfg" ]; then
    log "CASE_MISSING $case"
    continue
  fi
  # 编码的格式与质量取当次配置；假值取默认，与遗留的 `output_format || 'jpeg'`、`quality || 100` 一致。
  fmt="$(jq -r '.options.output_format // "jpeg"' "$cfg")"
  quality="$(jq -r '.options.quality // 100' "$cfg")"
  ext=".jpg"
  [ "$fmt" = webp ] && ext=".webp"
  for fixture in $FIXTURES; do
    if [ ! -d "$MIG/golden-meta/$case/dump/$fixture" ]; then
      log "FIXTURE_MISSING $case/$fixture"
      continue
    fi
    rust_out="$OUT/rust/$case/$fixture"
    mkdir -p "$(dirname "$rust_out")"
    total=$((total + 1))
    if ! "$CLI" render-steps --golden "$MIG/golden-meta/$case" --fixture "$fixture" --out "$rust_out" > "$rust_out.log" 2>&1; then
      printf '%s/%s RENDER_STEPS_FAIL %s\n' "$case" "$fixture" "$(tail -1 "$rust_out.log" | cut -c1-160)" >> "$SUMMARY"
      continue
    fi
    encoded="$rust_out/encoded$ext"
    if "$CLI" encode --in "$rust_out/composite.png" --format "$fmt" --quality "$quality" --out "$encoded" \
      --source "$MIG/fixtures/$fixture.jpg" >> "$rust_out.log" 2>&1; then
      compare_steps "$case" "$fixture" "$rust_out" --encode "$encoded"
    else
      printf '%s/%s ENCODE_FAIL %s\n' "$case" "$fixture" "$(tail -1 "$rust_out.log" | cut -c1-160)" >> "$SUMMARY"
      compare_steps "$case" "$fixture" "$rust_out"
    fi
    code=$?
    [ "$code" -eq 0 ] && passed=$((passed + 1))
    printf '%s/%s EXIT=%s %s\n' "$case" "$fixture" "$code" "$(tail -1 "$rust_out.compare.log")" >> "$SUMMARY"
  done
done
log "STEPS_COMPARE 夹具 ${passed}/${total} 全层达标（逐夹具结果在 ${SUMMARY}）"
grep -v " EXIT=0 RESULT: PASS$" "$SUMMARY" | tee -a "$LOG"
uv run python3 "$MIG/tools/compare-summary.py" steps "$OUT" 2>&1 | tee -a "$LOG"

bash "$MIG/tools/review-tail.sh" "$OUT" T7 tasks/T7/omp-report.md
