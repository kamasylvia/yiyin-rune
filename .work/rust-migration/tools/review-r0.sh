#!/usr/bin/env bash
# R0（核心 crate 改名：yiyin-core → framing-core）评审用的机械验证。
#   1. 工程门槛七项加分支覆盖率（覆盖率看 crates/framing-core/src/ 与 crates/yiyin-platform/src/）；
#   2. 改名是不是纯机械替换：rename-check.py 把盘上的文件与派遣前拍的「预期替换后的哈希」逐个比，
#      并数盘上残留的旧名。允许与预期替换不同的只有 crates/framing-core/src/lib.rs 的 crate 文档；
#   3. 根 Cargo.toml 与根 Cargo.lock 相对派遣前的差异（锁只应差包名那几行）；
#   4. 两个按路径依赖核心的桥接 crate 还能编（各自目录里，--locked）；
#   5. 收尾检查（改动范围、报告在盘、行数上限、unwrap/expect）。
# 派遣前要先拍快照（五条命令各发一次：安全 hook 会把「cp 与别的命令拼在一起」判成写源码）：
#   uv run python3 .work/rust-migration/tools/protected-files.py snap .work/rust-migration/runs/R0-protected-before.txt
#   cp Cargo.toml .work/rust-migration/runs/R0-Cargo.toml.before
#   cp Cargo.lock .work/rust-migration/runs/R0-Cargo.lock.before
#   uv run python3 .work/rust-migration/tools/rename-check.py snap .work/rust-migration/runs/R0-rename-before.txt
# 结果写到 .work/rust-migration/runs/R0-rename/review-run.log。
# 变量后面紧跟中文或全角符号的一律写成 ${变量}：macOS 自带的 bash 3.2 会把多字节字符并进变量名，在 set -u 下报 unbound variable。
set -uo pipefail

REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
MIG="$REPO/.work/rust-migration"
OUT="$MIG/runs/R0-rename"
LOG="$OUT/review-run.log"
mkdir -p "$OUT"
: > "$LOG"
log() { printf '%s\n' "$*" | tee -a "$LOG"; }

cd "$REPO"
bash "$MIG/tools/gates.sh" "$OUT" "/crates/framing-core/src/" "/crates/yiyin-platform/src/"

log "== 改名是不是纯机械替换（rename-check.py，与派遣前的预期替换比）=="
uv run python3 "$MIG/tools/rename-check.py" check "$MIG/runs/R0-rename-before.txt" > "$OUT/rename-check.log" 2>&1
log "RENAME_CHECK_EXIT=$?（允许的不同只有 crates/framing-core/src/lib.rs 的 crate 文档；缺、多、残留都必须是 0）"
grep -E '^(RENAME_CHECK|OLD_NAME_LEFT|  缺|  多|  不同|  残留)' "$OUT/rename-check.log" | tee -a "$LOG"

log "== 根 Cargo.toml 相对派遣前的差异 =="
diff "$MIG/runs/R0-Cargo.toml.before" Cargo.toml 2>&1 | tee -a "$LOG"
log "ROOT_CARGO_DIFF_LINES=$(diff "$MIG/runs/R0-Cargo.toml.before" Cargo.toml 2>/dev/null | grep -c '^[<>]')（预期 2：第 12 行的新旧两版）"

log "== 根 Cargo.lock 相对派遣前的差异（只应是包名那几行，版本与校验和都不变）=="
diff "$MIG/runs/R0-Cargo.lock.before" Cargo.lock > "$OUT/cargo-lock.diff" 2>&1
log "ROOT_LOCK_DIFF_LINES=$(grep -c '^[<>]' "$OUT/cargo-lock.diff")"
grep '^[<>]' "$OUT/cargo-lock.diff" | head -20 | tee -a "$LOG"
log "LOCK_DIFF_NOT_ABOUT_NAME=$(grep '^[<>]' "$OUT/cargo-lock.diff" | grep -v -E 'yiyin-core|framing-core' | wc -l | tr -d ' ')（要求 0：差异行里没有与包名无关的）"

log "== 两个桥接 crate 还能编（它们按路径依赖核心；各自目录里，--locked）=="
for d in rust/object-rs rust/translate-rs; do
  (cd "$REPO/$d" && cargo build --locked) >> "$LOG" 2>&1
  log "BRIDGE_BUILD_${d##*/}_EXIT=$?"
done

bash "$MIG/tools/review-tail.sh" "$OUT" R0 tasks/R0/omp-report.md
