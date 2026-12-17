#!/usr/bin/env bash
# T3 评审用的机械验证：工程门槛、覆盖率、默认配置逐字节对照、P1 对照复跑、改动范围。
# 结果写到 .work/rust-migration/runs/T3-config-template-naming/review-run.log
set -uo pipefail

REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
MIG="$REPO/.work/rust-migration"
OUT="$MIG/runs/T3-config-template-naming"
LOG="$OUT/review-run.log"
mkdir -p "$OUT"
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

log "toolchain: $(cargo --version) | active: $(rustup show active-toolchain 2>&1 | head -1)"

run "BUILD_LOCKED" cargo build --locked
run "NEXTEST" cargo nextest run --all-targets
run "TEST_DOC" cargo test --doc
run "CLIPPY" cargo clippy --all-targets --all-features --locked -- -D warnings
run "FMT" cargo fmt --all -- --check
run "DENY" cargo deny check
run "MACHETE" cargo machete

log "== 分支覆盖率 =="
# 分支覆盖要用不稳定的 -Z 选项，stable 需经 RUSTC_BOOTSTRAP 放行；只用于这次测量，不用于构建产品。
RUSTC_BOOTSTRAP=1 cargo llvm-cov --branch --ignore-filename-regex '(tests|benches)/' --json --output-path "$OUT/cov.json" > "$OUT/cov.log" 2>&1
log "COV_EXIT=$?"
if [ -s "$OUT/cov.json" ]; then
  uv run python3 "$MIG/tools/cov-summary.py" "$OUT/cov.json" "/crates/yiyin-core/src/" 2>&1 | tee -a "$LOG"
else
  log "COV_JSON_MISSING（ llvm-cov 退出码见上，末尾输出如下 ）"
  tail -15 "$OUT/cov.log" | tee -a "$LOG"
fi

log "== 默认配置逐字节对照 =="
run "BUILD_RELEASE" cargo build --release --locked
target/release/yiyin-cli config default --version 1.7.1 > "$OUT/default-config.json" 2>> "$LOG"
log "CONFIG_DEFAULT_EXIT=$?"
uv run python3 "$MIG/tools/check-default-config.py" "$OUT/default-config.json" 2>&1 | tee -a "$LOG"
log "DEFAULT_CONFIG_CHECK_EXIT=${PIPESTATUS[0]}"

log "== P1 对照复跑（先 build 再 diff，见 p1-diff.sh）=="
bash "$MIG/tools/p1-diff.sh" "$OUT" temp-rs translate-rs util-rs calc-rs object-rs common-rs exif-format-rs normalize-rs

log "== 改动范围 =="
# 受保护文件：除根 Cargo.toml / Cargo.lock 外都不该变
shasum -a 256 -c "$MIG/runs/T3-protected-before.sha256" 2>&1 | tee -a "$LOG"
git status --short | tee -a "$LOG"
log "== 遗留文件 numstat（应与开工前一致）=="
git diff --numstat -- electron web package.json .gitignore | tee -a "$LOG"
log "== bridge 生成文件是否被改 =="
for f in rust/temp-rs/src/js.rs rust/temp-rs/src/wire.rs rust/temp-rs/index.cjs rust/common-rs/src/wire.rs rust/exif-format-rs/src/wire.rs; do
  [ -f "$f" ] && log "$f mtime $(stat -f '%Sm' -t '%m-%d %H:%M' "$f")"
done
log "== 行数上限 =="
find crates -name '*.rs' -exec wc -l {} + | sort -rn | head -8 | tee -a "$LOG"
log "== port.rs 是否只是薄适配（不得含第二份实现）=="
wc -l rust/*/src/port.rs | tee -a "$LOG"
grep -n "yiyin_core\|yiyin-core" rust/*/src/port.rs rust/*/Cargo.toml | cut -c1-120 | tee -a "$LOG"
log "REVIEW_DONE"
