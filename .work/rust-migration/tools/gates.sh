#!/usr/bin/env bash
# 各任务评审共用的工程门槛，逐项把退出码追加到评审日志。
# 用法：gates.sh <运行记录目录> <覆盖率路径片段> [<覆盖率路径片段>...]
# 顺序：debug 构建、nextest、doctest、clippy、fmt、deny、machete、分支覆盖率、release 构建。
# 本脚本不因单项失败而中止，也不单独给出结论，由评审人看日志里各行的 EXIT=。
# 一次只跑一个 cargo 命令：本机内存紧张，和 omp 的构建并行会互相拖到换页。
set -uo pipefail

OUT="${1:?usage: gates.sh <运行记录目录> <覆盖率路径片段>...}"
shift
TOOLS_DIR="$(cd "$(dirname "$0")" && pwd)"
REPO="$(cd "$TOOLS_DIR/../../.." && pwd)"
LOG="$OUT/review-run.log"
mkdir -p "$OUT"
cd "$REPO"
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
  uv run python3 "$TOOLS_DIR/cov-summary.py" "$OUT/cov.json" "$@" 2>&1 | tee -a "$LOG"
else
  log "COV_JSON_MISSING（llvm-cov 末尾输出如下）"
  tail -15 "$OUT/cov.log" | tee -a "$LOG"
fi

log "== release 构建（对照用）=="
run "BUILD_RELEASE" cargo build --release --locked
