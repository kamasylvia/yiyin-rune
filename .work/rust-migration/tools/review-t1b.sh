#!/usr/bin/env bash
# T1b 评审用的机械验证：依赖 rev、构建、无头产物、workspace 隔离、改动范围。
# 结果写到 .work/rust-migration/runs/T1b-rune-feasibility-probe/review-run.log
set -uo pipefail

REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
MIG="$REPO/.work/rust-migration"
OUT="$MIG/runs/T1b-rune-feasibility-probe"
PROBE="$REPO/probes/rune-probe"
LOG="$OUT/review-run.log"
REV="ef68f8bd65015466e4592123b2da3eae6c025ef7"
mkdir -p "$OUT"
cd "$REPO"
: > "$LOG"
log() { printf '%s\n' "$*" | tee -a "$LOG"; }
run() { local name="$1"; shift; "$@" >> "$LOG" 2>&1; local code=$?; log "$name EXIT=$code"; return $code; }

log "== 1. 依赖 rev =="
grep -n -B1 -A2 'source = "git+https://github.com/anomalyco/rune' "$PROBE/Cargo.lock" | grep -E '^name|source' | paste - - | sed 's/ --$//' | tee -a "$LOG"
log "RUNE_FAMILY_CRATES=$(grep -c 'git+https://github.com/anomalyco/rune' "$PROBE/Cargo.lock")"
log "RUNE_REV_MATCH=$(grep -c "git+https://github.com/anomalyco/rune?rev=$REV#" "$PROBE/Cargo.lock")"
log "OTHER_REVS=$(grep 'git+https://github.com/anomalyco/rune?rev=' "$PROBE/Cargo.lock" | grep -vc "$REV")"
log "TOTAL_DEPS=$(grep -c '^name = ' "$PROBE/Cargo.lock")"

log "== workspace 隔离 =="
(cd "$PROBE" && cargo metadata --no-deps --format-version 1 2>> "$LOG" | uv run python3 -c 'import json,sys; d=json.load(sys.stdin); print("PROBE_WORKSPACE_ROOT", d["workspace_root"]); print("PROBE_TARGET_DIR", d["target_directory"])') 2>&1 | tee -a "$LOG"
(cd "$REPO" && cargo metadata --no-deps --format-version 1 2>/dev/null | uv run python3 -c 'import json,sys; d=json.load(sys.stdin); print("ROOT_MEMBERS", sorted(p["name"] for p in d["packages"]))') 2>&1 | tee -a "$LOG"
log "ROOT_CARGO_LOCK_SAME=$(shasum -a 256 Cargo.lock | cut -d' ' -f1 | diff -q - "$MIG/runs/T1-workspace-scaffold/cargo-lock-before-t1b.sha" >/dev/null && echo yes || echo NO)"

log "== 2. 构建 =="
(cd "$PROBE" && /usr/bin/time -p cargo build --release --locked) > "$OUT/review-build.log" 2>&1
log "BUILD_RELEASE_EXIT=$? $(grep -E '^real' "$OUT/review-build.log" | tail -1)"
log "BIN_SIZE=$(stat -f '%z' "$PROBE/target/release/rune-probe" 2>/dev/null) bytes"
log "TARGET_SIZE=$(du -sh "$PROBE/target" 2>/dev/null | cut -f1)"

log "== 3. 无头产物 =="
(cd "$PROBE" && find out -type f 2>/dev/null | sort) | tee -a "$LOG"
for f in "$PROBE"/out/*.png; do [ -f "$f" ] && log "PNG $(basename "$f") $(stat -f '%z bytes' "$f") $(file -b "$f" | cut -c1-60)"; done

log "== 4. 元素树里要能找到的东西 =="
uv run python3 - "$PROBE/out" <<'PY' 2>&1 | tee -a "$LOG"
import json, pathlib, sys
root = pathlib.Path(sys.argv[1])
def walk(node, out, depth=0):
    if isinstance(node, dict):
        text = " ".join(str(node.get(k, "")) for k in ("text", "label", "value", "id", "role", "kind", "type", "name") if node.get(k) is not None)
        if text.strip():
            out.append("  " * depth + text[:140])
        for key, value in node.items():
            if isinstance(value, (dict, list)):
                walk(value, out, depth + 1)
    elif isinstance(node, list):
        for item in node:
            walk(item, out, depth)
for path in sorted(root.glob("*.json")):
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except Exception as e:
        print(f"{path.name}: 不是合法 JSON（{e}）"); continue
    lines = []
    walk(data, lines)
    print(f"--- {path.name}: {len(lines)} 个带文本的节点")
    for line in lines[:60]:
        print("   " + line)
PY

log "== 5/6. 改动范围 =="
git status --short | tee -a "$LOG"
log "GITIGNORE_NUMSTAT: $(git diff --numstat -- .gitignore)"
log "LEGACY_NUMSTAT:"
git diff --numstat -- electron web package.json | tee -a "$LOG"
log "PROBE_FORBID: $(grep -c 'forbid(unsafe_code)' "$PROBE/src/"*.rs | tr '\n' ' ')"
log "REVIEW_DONE"
