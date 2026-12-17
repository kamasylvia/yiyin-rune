#!/usr/bin/env bash
# T8 评审用的机械验证：工程门槛、40 个黄金用例的整管线对照、确定性、基准、改动范围。
# 派遣前要先拍快照：
#   uv run python3 .work/rust-migration/tools/protected-files.py snap .work/rust-migration/runs/T8-protected-before.txt
#   cp Cargo.toml .work/rust-migration/runs/T8-Cargo.toml.before
# 结果写到 .work/rust-migration/runs/T8-pipeline-cli/review-run.log，Rust 输出在同目录 rust/ 下。
# 整管线要处理全尺寸夹具，内存占用不小：等 omp 的构建结束后再跑。
set -uo pipefail

REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
MIG="$REPO/.work/rust-migration"
OUT="$MIG/runs/T8-pipeline-cli"
LOG="$OUT/review-run.log"
mkdir -p "$OUT"
: > "$LOG"
log() { printf '%s\n' "$*" | tee -a "$LOG"; }

bash "$MIG/tools/gates.sh" "$OUT" "/crates/yiyin-core/src/pipeline/"

CLI="$REPO/target/release/yiyin-cli"
FONTS="$REPO/web/assets/font"
LOGOS="$REPO/web/public/logo"
ROOT="$OUT/rust"
mkdir -p "$ROOT"

run_job() { # run_job <任务名> <输出目录> [额外参数...]；任务文件取 golden/jobs/<任务名>.json，--out 覆盖其中的 outDir
  local name="$1" out="$2"
  shift 2
  mkdir -p "$out"
  "$CLI" run --job "$MIG/golden/jobs/$name.json" --out "$out" --fonts "$FONTS" --logos "$LOGOS" "$@" > "$out.log" 2>&1
}

log "== 40 个黄金用例的整管线 =="
RUNS="$OUT/run.summary"
: > "$RUNS"
for job in "$MIG"/golden/jobs/*.json; do
  name="$(basename "$job" .json)"
  [ "$name" = bench ] && continue
  if run_job "$name" "$ROOT/$name"; then
    echo "$name RUN_OK" >> "$RUNS"
  else
    echo "$name RUN_FAIL $(tail -1 "$ROOT/$name.log" | cut -c1-160)" >> "$RUNS"
  fi
done
grep -v " RUN_OK$" "$RUNS" | tee -a "$LOG"
log "RUN_JOBS $(grep -c ' RUN_OK$' "$RUNS") 个任务跑通"
uv run --with pillow --with numpy python3 "$MIG/tools/compare-case.py" --all --rust-root "$ROOT" --json "$OUT/compare-case.json" 2>&1 | tee -a "$LOG"
log "COMPARE_CASE_EXIT=${PIPESTATUS[0]}"

log "== 确定性：default 任务连跑两次，比对 output/ 与 dump/ 下全部文件的 SHA-256 =="
run_job default "$OUT/repeat/a" || log "REPEAT_A_FAIL $(tail -1 "$OUT/repeat/a.log" | cut -c1-160)"
run_job default "$OUT/repeat/b" || log "REPEAT_B_FAIL $(tail -1 "$OUT/repeat/b.log" | cut -c1-160)"
for side in a b; do
  (cd "$OUT/repeat/$side" && find output dump -type f | sort | xargs shasum -a 256) > "$OUT/repeat/$side.sha256"
done
diff "$OUT/repeat/a.sha256" "$OUT/repeat/b.sha256" | tee -a "$LOG"
log "REPEAT_SAME_EXIT=${PIPESTATUS[0]}（0 表示两次全等）；比对文件数 $(wc -l < "$OUT/repeat/a.sha256" | tr -d ' ')"

log "== 基准：bench 任务以 --jobs 2 跑一次，数字供入账 =="
if run_job bench "$OUT/bench" --jobs 2; then
  cp "$OUT/bench/timing.json" "$OUT/bench-timing-review.json"
  cat "$OUT/bench-timing-review.json" | tee -a "$LOG"
else
  log "BENCH_FAIL $(tail -1 "$OUT/bench.log" | cut -c1-160)"
fi

bash "$MIG/tools/review-tail.sh" "$OUT" T8 tasks/T8/omp-report.md
