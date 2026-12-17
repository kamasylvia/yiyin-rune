#!/usr/bin/env bash
# T0c 评审用的机械验证：峰值内存字段、生效配置落盘、非默认配置生效、同名输入保护、用户目录不变。
# 结果写到 .work/rust-migration/runs/T0c-harness-hardening/review-run.log
set -uo pipefail

REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
OUT="$REPO/.work/rust-migration/runs/T0c-harness-hardening"
JOB="$REPO/scripts/legacy-batch/example-job.json"
USERDATA="$HOME/Library/Application Support/yiyin"
FIXTURES="/tmp/yiyin-review-fixtures"
LOG="$OUT/review-run.log"
WORK="/tmp/yiyin-review-t0c"

cd "$REPO"
: > "$LOG"
log() { printf '%s\n' "$*" | tee -a "$LOG"; }

snapshot_user_data() {
  if [ -d "$USERDATA" ]; then
    find "$USERDATA" -type f -exec stat -f '%N %m %z' {} \; | sort
  else
    echo "<no userdata dir>"
  fi
}

hash_products() {
  ( cd "$1" && find output dump -type f -print0 | sort -z | xargs -0 shasum -a 256 )
}

snapshot_user_data > "$OUT/userdata-before.txt"

log "== yarn build =="
yarn build > "$OUT/review-build.log" 2>&1
log "BUILD_EXIT=$?"

log "== run 1 =="
yarn batch --job "$JOB" > "$OUT/review-run1.log" 2>&1
log "RUN1_EXIT=$?"
hash_products /tmp/yiyin-batch-out > "$OUT/run1.sha"
shasum -a 256 /tmp/yiyin-batch-out/effective-config.json > "$OUT/eff1.sha"
log "RUN1_FILES=$(wc -l < "$OUT/run1.sha" | tr -d ' ')"

log "== timing.json =="
cat /tmp/yiyin-batch-out/timing.json | tee -a "$LOG"
log "== effective-config.json head =="
head -5 /tmp/yiyin-batch-out/effective-config.json | tee -a "$LOG"
uv run python3 - <<'PY' 2>&1 | tee -a "$LOG"
import json, pathlib
raw = pathlib.Path("/tmp/yiyin-batch-out/effective-config.json").read_text(encoding="utf-8")
data = json.loads(raw)
t = json.loads(pathlib.Path("/tmp/yiyin-batch-out/timing.json").read_text())
two_space = raw.splitlines()[1].startswith("  \"") and not raw.splitlines()[1].startswith("   ")
print("EFFECTIVE_JSON_VALID keys=%d two_space_indent=%s" % (len(data), two_space))
print("TIMING_HAS_PEAK=%s peakKb=%s processCount=%s tasks=%d" % (
    "peakWorkingSetKb" in t and "processCountAtPeak" in t, t.get("peakWorkingSetKb"), t.get("processCountAtPeak"), len(t.get("tasks", []))))
PY

log "== run 2 =="
yarn batch --job "$JOB" > "$OUT/review-run2.log" 2>&1
log "RUN2_EXIT=$?"
hash_products /tmp/yiyin-batch-out > "$OUT/run2.sha"
shasum -a 256 /tmp/yiyin-batch-out/effective-config.json > "$OUT/eff2.sha"
if diff -q "$OUT/run1.sha" "$OUT/run2.sha" > /dev/null; then log "OUTPUT_DUMP_IDENTICAL"; else log "OUTPUT_DUMP_DIFFER"; fi
if diff -q "$OUT/eff1.sha" "$OUT/eff2.sha" > /dev/null; then log "EFFECTIVE_IDENTICAL"; else log "EFFECTIVE_DIFFER"; fi

log "== non-default options job =="
rm -rf "$WORK" && mkdir -p "$WORK"
uv run python3 - <<'PY'
import json, pathlib
fx = pathlib.Path("/tmp/yiyin-review-fixtures")
job = {
    "config": {"options": {"bg_rate_show": True, "bg_rate": {"w": 1, "h": 1}, "solid_bg": True}},
    "inputs": [str(fx / "nikon_z62_landscape.jpg"), str(fx / "canon_r5_square_dark.jpg")],
    "outDir": "/tmp/yiyin-review-t0c/out",
}
pathlib.Path("/tmp/yiyin-review-t0c/job.json").write_text(json.dumps(job, ensure_ascii=False, indent=2))
PY
yarn batch --job "$WORK/job.json" > "$OUT/review-custom.log" 2>&1
log "CUSTOM_EXIT=$?"
uv run python3 - <<'PY' 2>&1 | tee -a "$LOG"
import json, pathlib
base = pathlib.Path("/tmp/yiyin-review-t0c/out")
eff = json.loads((base / "effective-config.json").read_text())
o = eff["options"]
print("EFFECTIVE_OPTIONS bg_rate_show=%s bg_rate=%s solid_bg=%s" % (o["bg_rate_show"], o["bg_rate"], o["solid_bg"]))
ok = o["bg_rate_show"] is True and o["bg_rate"] == {"w": 1, "h": 1} and o["solid_bg"] is True
for name in ("nikon_z62_landscape", "canon_r5_square_dark"):
    g = json.loads((base / "dump" / name / "geometry.json").read_text())
    bg = g["bg"]
    square = bg["w"] == bg["h"]
    overlay_is_null = g["mask"]["overlayColor"] is None
    print("GEOMETRY %s bg=%sx%s square=%s overlay(solid→null)=%s" % (name, bg["w"], bg["h"], square, overlay_is_null))
    ok = ok and square and overlay_is_null
print("CUSTOM_CONFIG_EFFECTIVE=%s" % ok)
PY

log "== same-name inputs job =="
mkdir -p "$WORK/dup"
cp "$FIXTURES/noexif_small_normal.jpg" "$WORK/dup/same.jpg"
cp "$FIXTURES/noexif_small_normal.jpg" "$WORK/dup/same.png"
uv run python3 - <<'PY'
import json, pathlib
job = {"config": {}, "inputs": ["/tmp/yiyin-review-t0c/dup/same.jpg", "/tmp/yiyin-review-t0c/dup/same.png"], "outDir": "/tmp/yiyin-review-t0c/dup-out"}
pathlib.Path("/tmp/yiyin-review-t0c/dup-job.json").write_text(json.dumps(job))
PY
yarn batch --job "$WORK/dup-job.json" > "$OUT/review-dup.log" 2>&1
log "DUP_EXIT=$?"
tail -3 "$OUT/review-dup.log" | tee -a "$LOG"
if [ -d "$WORK/dup-out" ]; then log "DUP_OUT_CREATED=yes"; else log "DUP_OUT_CREATED=no"; fi

snapshot_user_data > "$OUT/userdata-after.txt"
if diff -q "$OUT/userdata-before.txt" "$OUT/userdata-after.txt" > /dev/null; then log "USERDATA_UNCHANGED"; else log "USERDATA_CHANGED"; fi
log "REVIEW_DONE"
