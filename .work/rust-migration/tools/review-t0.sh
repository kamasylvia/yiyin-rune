#!/usr/bin/env bash
# T0 评审用的机械验证：构建、两次批量运行比对、用户目录前后对比。
# 结果写到 .work/rust-migration/runs/T0-legacy-batch-harness/review-run.log
set -uo pipefail

REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
OUT="$REPO/.work/rust-migration/runs/T0-legacy-batch-harness"
JOB="$REPO/scripts/legacy-batch/example-job.json"
USERDATA="$HOME/Library/Application Support/yiyin"
BATCH_OUT="/tmp/yiyin-batch-out"
LOG="$OUT/review-run.log"

cd "$REPO"
: > "$LOG"

snapshot_user_data() {
  if [ -d "$USERDATA" ]; then
    find "$USERDATA" -type f -exec stat -f '%N %m %z' {} \; | sort
  else
    echo "<no userdata dir>"
  fi
}

log() { printf '%s\n' "$*" | tee -a "$LOG"; }

snapshot_user_data > "$OUT/userdata-before.txt"

log "== yarn build =="
yarn build > "$OUT/review-build.log" 2>&1
log "BUILD_EXIT=$?"

log "== fixtures =="
rm -rf /tmp/yiyin-review-fixtures
yarn batch --make-fixtures /tmp/yiyin-review-fixtures > "$OUT/review-fixtures.log" 2>&1
log "FIXTURES_EXIT=$?"

log "== run 1 =="
yarn batch --job "$JOB" > "$OUT/review-run1.log" 2>&1
log "RUN1_EXIT=$?"
( cd "$BATCH_OUT" && find output dump -type f | sort | xargs shasum -a 256 ) > "$OUT/run1.sha" 2>/dev/null
log "RUN1_FILES=$(wc -l < "$OUT/run1.sha" | tr -d ' ')"

snapshot_user_data > "$OUT/userdata-after-run1.txt"
if diff -q "$OUT/userdata-before.txt" "$OUT/userdata-after-run1.txt" > /dev/null; then
  log "USERDATA_UNCHANGED_RUN1"
else
  log "USERDATA_CHANGED_RUN1"
  diff "$OUT/userdata-before.txt" "$OUT/userdata-after-run1.txt" | tee -a "$LOG"
fi

log "== run 2 =="
yarn batch --job "$JOB" > "$OUT/review-run2.log" 2>&1
log "RUN2_EXIT=$?"
( cd "$BATCH_OUT" && find output dump -type f | sort | xargs shasum -a 256 ) > "$OUT/run2.sha" 2>/dev/null
log "RUN2_FILES=$(wc -l < "$OUT/run2.sha" | tr -d ' ')"

if diff -q "$OUT/run1.sha" "$OUT/run2.sha" > /dev/null; then
  log "OUTPUT_DUMP_IDENTICAL"
else
  log "OUTPUT_DUMP_DIFFER"
  diff "$OUT/run1.sha" "$OUT/run2.sha" | head -40 | tee -a "$LOG"
fi

snapshot_user_data > "$OUT/userdata-after-run2.txt"
if diff -q "$OUT/userdata-before.txt" "$OUT/userdata-after-run2.txt" > /dev/null; then
  log "USERDATA_UNCHANGED_RUN2"
else
  log "USERDATA_CHANGED_RUN2"
fi

log "== fixtures determinism =="
rm -rf /tmp/yiyin-review-fixtures-2
yarn batch --make-fixtures /tmp/yiyin-review-fixtures-2 > "$OUT/review-fixtures2.log" 2>&1
log "FIXTURES2_EXIT=$?"
( cd /tmp/yiyin-review-fixtures && find . -name '*.jpg' | sort | xargs shasum -a 256 ) > "$OUT/fix1.sha"
( cd /tmp/yiyin-review-fixtures-2 && find . -name '*.jpg' | sort | xargs shasum -a 256 ) > "$OUT/fix2.sha"
if diff -q "$OUT/fix1.sha" "$OUT/fix2.sha" > /dev/null; then
  log "FIXTURES_IDENTICAL"
else
  log "FIXTURES_DIFFER"
fi

log "== out dir layout =="
( cd "$BATCH_OUT" && find . -maxdepth 2 | sort | head -60 ) | tee -a "$LOG"
log "== timing =="
cat "$BATCH_OUT/timing.json" | tee -a "$LOG"
log "REVIEW_DONE"
