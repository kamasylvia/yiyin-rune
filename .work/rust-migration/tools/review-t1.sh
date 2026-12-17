#!/usr/bin/env bash
# T1 评审用的机械验证：workspace 脚手架的 11 条验收逐条实测。
# 结果写到 .work/rust-migration/runs/T1-workspace-scaffold/review-run.log
set -uo pipefail

REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
OUT="$REPO/.work/rust-migration/runs/T1-workspace-scaffold"
LOG="$OUT/review-run.log"
OHR="$(cd "$(realpath ~/.agents/skills/ohmyrust/scripts)" && pwd)"

cd "$REPO"
: > "$LOG"
log() { printf '%s\n' "$*" | tee -a "$LOG"; }
run() { # run <名称> <命令...>：记录退出码，输出追加到日志
  local name="$1"; shift
  "$@" >> "$LOG" 2>&1
  local code=$?
  log "$name EXIT=$code"
  return $code
}

log "toolchain: $(cargo --version) | $(rustc --version) | CARGO_HOME=${CARGO_HOME:-<unset>}"
log "active toolchain: $(rustup show active-toolchain 2>&1 | head -1)"

run "BUILD_LOCKED" cargo build --locked
run "TEST_ALL_TARGETS" cargo test --all-targets
run "TEST_DOC" cargo test --doc
run "CLIPPY" cargo clippy --all-targets --all-features --locked -- -D warnings
run "FMT" cargo fmt --all -- --check
run "DENY" cargo deny check
run "MACHETE" cargo machete

log "== ohmyrust audit =="
node "$OHR/audit.mjs" --cwd "$REPO" --json > "$OUT/audit.json" 2>> "$LOG"
log "AUDIT_EXIT=$?"
uv run python3 - "$OUT/audit.json" <<'PY' 2>&1 | tee -a "$LOG"
import json, pathlib, sys
try:
    data = json.loads(pathlib.Path(sys.argv[1]).read_text())
    print("AUDIT status=%s score=%s errors=%s warnings=%s" % (
        data.get("status"), data.get("score"), data.get("errors", data.get("error_count")), data.get("warnings", data.get("warning_count"))))
except Exception as e:
    print("AUDIT_PARSE_FAILED", e)
PY

log "== ohmyrust gate =="
node "$OHR/gate.mjs" --cwd "$REPO" --json > "$OUT/gate.json" 2>> "$LOG"
log "GATE_EXIT=$?"
uv run python3 - "$OUT/gate.json" <<'PY' 2>&1 | tee -a "$LOG"
import json, pathlib, sys
try:
    data = json.loads(pathlib.Path(sys.argv[1]).read_text())
    print("GATE status=%s score=%s degraded=%s" % (data.get("status"), data.get("score"), data.get("degraded")))
    for key, value in (data.get("steps") or data.get("checks") or data.get("results") or {}).items():
        status = value.get("status") if isinstance(value, dict) else value
        print("   %s: %s" % (key, status))
except Exception as e:
    print("GATE_PARSE_FAILED", e)
PY

run "BUILD_RELEASE" cargo build --release --locked
VERSION_OUTPUT="$(target/release/yiyin-cli --version 2>&1)"
log "VERSION_OUTPUT=$VERSION_OUTPUT"

log "== git visibility =="
git status --short | tee -a "$LOG"
git check-ignore -q Cargo.lock && log "CARGO_LOCK_IGNORED" || log "CARGO_LOCK_VISIBLE"
git check-ignore -q target && log "TARGET_IGNORED" || log "TARGET_VISIBLE"
git check-ignore -q .work/rust-migration/golden/x && log "GOLDEN_IGNORED" || log "GOLDEN_VISIBLE"

log "== legacy files untouched by T1 (numstat) =="
git diff --numstat | tee -a "$LOG"

log "== lint sanity =="
grep -n "forbid(unsafe_code)\|deny(missing_docs)" crates/*/src/*.rs | tee -a "$LOG"
grep -c "reason" crates/*/src/*.rs | tee -a "$LOG"
log "REVIEW_DONE"
