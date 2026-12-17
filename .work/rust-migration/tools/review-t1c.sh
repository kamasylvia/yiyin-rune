#!/usr/bin/env bash
# T1c（gpui 可行性探针，外加 rune 侧的对比屏）评审用的范围核对。只核改动范围、依赖锁定与证据文件是否齐全，
# 不跑任何构建；验收清单里的构建耗时、快照目检、元素树内容、对比屏的 bounds 由评审人手工做（见任务书）。
# 派遣前要先拍快照（五条命令各发一次：安全 hook 会把「cp 与别的命令拼在一起」判成写源码）：
#   uv run python3 .work/rust-migration/tools/protected-files.py snap .work/rust-migration/runs/T1c-protected-before.txt
#   cp Cargo.toml .work/rust-migration/runs/T1c-Cargo.toml.before
#   cp Cargo.lock .work/rust-migration/runs/T1c-Cargo.lock.before
#   find crates -type f \( -name '*.rs' -o -name 'Cargo.toml' \) -print0 | sort -z | xargs -0 shasum -a 256 > .work/rust-migration/runs/T1c-crates-before.txt
#   find probes/rune-probe/out -type f -print0 | sort -z | xargs -0 shasum -a 256 > .work/rust-migration/runs/T1c-rune-out-before.txt
# omp 还在跑时不要完整跑本脚本（第 5 节要在探针目录里调 cargo）；只想空跑其余各节时设 T1C_NO_CARGO=1。
# 结果写到 .work/rust-migration/runs/t1c-review/review-run.log；退出码是不通过的项数（0 表示全过）。
# 变量后面紧跟中文或全角符号的一律写成 ${变量}：macOS 自带的 bash 3.2 会把多字节字符并进变量名，在 set -u 下报 unbound variable。
set -uo pipefail

REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
MIG="$REPO/.work/rust-migration"
OUT="$MIG/runs/t1c-review"
LOG="$OUT/review-run.log"
GP=probes/gpui-probe
RUNE_REV=ef68f8bd65015466e4592123b2da3eae6c025ef7
mkdir -p "$OUT"
: > "$LOG"
log() { printf '%s\n' "$*" | tee -a "$LOG"; }
fail=0
ok() { log "PASS  $*"; }
bad() { log "FAIL  $*"; fail=$((fail + 1)); }

cd "$REPO"

log "== 1. 根 workspace 的清单与锁：不许变 =="
cmp -s Cargo.toml "$MIG/runs/T1c-Cargo.toml.before" && ok "根 Cargo.toml 与派遣前相同" || bad "根 Cargo.toml 变了"
cmp -s Cargo.lock "$MIG/runs/T1c-Cargo.lock.before" && ok "根 Cargo.lock 与派遣前相同" || bad "根 Cargo.lock 变了"

log "== 2. crates/：不许被碰 =="
find crates -type f \( -name '*.rs' -o -name 'Cargo.toml' \) -print0 | sort -z | xargs -0 shasum -a 256 > "$OUT/crates-after.txt"
if diff "$MIG/runs/T1c-crates-before.txt" "$OUT/crates-after.txt" > "$OUT/crates.diff"; then
  ok "crates/ 下 $(wc -l < "$OUT/crates-after.txt" | tr -d ' ') 个文件与派遣前逐个相同"
else
  bad "crates/ 下有文件变了，见 crates.diff"
  head -20 "$OUT/crates.diff" | tee -a "$LOG"
fi

log "== 3. 受保护文件（probes/rune-probe/src 下与对比屏有关的新增或改动属预期，逐个看） =="
uv run python3 "$MIG/tools/protected-files.py" check "$MIG/runs/T1c-protected-before.txt" > "$OUT/protected-check.log" 2>&1
log "PROTECTED_CHECK_EXIT=$?（受保护清单里有 probes/rune-probe/src，T1c 允许往里加对比屏的源码，所以不为 0 属预期）"
grep -E '^(内容变了|被删除|新增|git 状态消失|git 状态新增)' "$OUT/protected-check.log" | tee -a "$LOG"
# 任务书允许在 probes/rune-probe/ 下加新文件：src 下的源码，以及 omp 用来整理元素树的 scripts/compare_tree.py。
odd="$(grep -E '^(内容变了|被删除|新增|git 状态消失|git 状态新增)' "$OUT/protected-check.log" | grep -v -E '  probes/rune-probe/src/' | grep -v -E '^新增[[:space:]]+probes/rune-probe/scripts/compare_tree\.py[[:space:]]*$' || true)"
if [ -n "$odd" ]; then bad "受保护文件里有 probes/rune-probe/src 与 scripts/compare_tree.py 之外的变化（见上）"; else ok "受保护文件里除 probes/rune-probe/src 与新文件 scripts/compare_tree.py 外没有变化，git 状态也没变"; fi

log "== 4. rune 探针：依赖锁里的 rev 与 T1b 留下的证据 =="
revs="$(grep -o 'anomalyco/rune?rev=[0-9a-f]*' probes/rune-probe/Cargo.lock | sort -u)"
log "Cargo.lock 里 rune 家族的来源：${revs}"
if [ "$revs" = "anomalyco/rune?rev=${RUNE_REV}" ]; then ok "rune 家族只有 ${RUNE_REV} 一个 rev"; else bad "rune 家族的 rev 不是只有 ${RUNE_REV}"; fi
find probes/rune-probe/out -type f -print0 | sort -z | xargs -0 shasum -a 256 > "$OUT/rune-out-after.txt"
lost=0
while IFS= read -r line; do
  if ! grep -qxF "$line" "$OUT/rune-out-after.txt"; then log "  变了或没了：${line##*  }"; lost=$((lost + 1)); fi
done < "$MIG/runs/T1c-rune-out-before.txt"
if [ "$lost" -eq 0 ]; then ok "T1b 留在 probes/rune-probe/out 的 $(wc -l < "$MIG/runs/T1c-rune-out-before.txt" | tr -d ' ') 个证据文件原样都在"; else bad "T1b 的证据文件有 ${lost} 个变了或没了"; fi

log "== 5. gpui 探针：锁定版本、workspace 根、依赖数 =="
if [ "${T1C_NO_CARGO:-0}" = "1" ]; then
  log "SKIP  设了 T1C_NO_CARGO=1，本节没跑"
elif [ ! -f "$GP/Cargo.lock" ]; then
  bad "没有 ${GP}/Cargo.lock"
else
  locked_version() { awk -v p="$1" '$0 == "name = \"" p "\"" { getline; print; exit }' "$GP/Cargo.lock"; }
  for pair in "gpui:0.3.0" "gpui_platform:0.3.0" "gpui-kit:1.0.0"; do
    got="$(locked_version "${pair%%:*}")"
    if [ "$got" = "version = \"${pair#*:}\"" ]; then ok "${pair%%:*} 锁在 ${pair#*:}"; else bad "${pair%%:*} 期望 ${pair#*:}，Cargo.lock 里是「${got}」"; fi
  done
  for pkg in gpui gpui_platform gpui-kit; do
    log "  ${pkg} 的来源行：$(awk -v p="$pkg" '$0 == "name = \"" p "\"" { getline; getline; print; exit }' "$GP/Cargo.lock")"
  done
  root="$(cd "$GP" && cargo metadata --no-deps --format-version 1 --locked 2>"$OUT/gpui-metadata.err" | grep -o '"workspace_root":"[^"]*"' | head -1)"
  log "WORKSPACE_ROOT=${root}（应当是 …/probes/gpui-probe 自己）"
  case "$root" in *'/probes/gpui-probe"') ok "gpui-probe 自成 workspace 根" ;; *) bad "gpui-probe 的 workspace_root 不是它自己，或 cargo metadata 没跑成" ;; esac
  count="$(cd "$GP" && cargo metadata --format-version 1 --locked 2>>"$OUT/gpui-metadata.err" | uv run python3 -c 'import json, sys; print(len(json.load(sys.stdin)["packages"]))')"
  log "GPUI_PROBE_PACKAGES=${count}（同口径的 T1b 数字：rune 探针 119 个，见 tasks/T1b/omp-report.md §5）"
fi

log "== 6. 证据文件 =="
for d in "$GP/out" probes/rune-probe/out; do
  for f in compare-1x.png compare-2x.png compare-tree.json; do
    if [ -s "${d}/${f}" ]; then ok "有 ${d}/${f}（$(wc -c < "${d}/${f}" | tr -d ' ') 字节）"; else bad "缺 ${d}/${f}"; fi
  done
done
log "两个探针 out/ 下的文件："
find "$GP/out" probes/rune-probe/out -maxdepth 1 -type f 2>/dev/null | sort | tee -a "$LOG"
if [ -s "$GP/REPORT.md" ]; then ok "有 ${GP}/REPORT.md（$(wc -l < "$GP/REPORT.md" | tr -d ' ') 行）"; else bad "没有 ${GP}/REPORT.md"; fi
if cmp -s "$GP/REPORT.md" "$MIG/tasks/T1c/omp-report.md"; then ok "REPORT.md 与 tasks/T1c/omp-report.md 内容相同"; else bad "REPORT.md 与 tasks/T1c/omp-report.md 不相同（或后者不存在）"; fi

log "== 7. 探针源码：入口的 forbid(unsafe_code) 与 600 行上限 =="
while IFS= read -r f; do
  if grep -q 'forbid(unsafe_code)' "$f"; then ok "$f 声明了 forbid(unsafe_code)"; else bad "$f 没有声明 forbid(unsafe_code)"; fi
done < <(find "$GP/src" probes/rune-probe/src -type f \( -name main.rs -o -name lib.rs -o -path '*/bin/*.rs' \) 2>/dev/null | sort)
long="$(find "$GP/src" probes/rune-probe/src -name '*.rs' -exec wc -l {} + 2>/dev/null | awk '$2 != "total" && $1 > 600')"
if [ -n "$long" ]; then bad "有超过 600 行的 .rs：${long}"; else ok "两个探针的 src 下没有超过 600 行的 .rs"; fi
for d in "$GP/src" probes/rune-probe/src; do
  log "  ${d}：$(find "$d" -name '*.rs' 2>/dev/null | wc -l | tr -d ' ') 个 .rs 文件，共 $(find "$d" -name '*.rs' -exec cat {} + 2>/dev/null | wc -l | tr -d ' ') 行"
done

log "REVIEW_T1C_SCOPE $([ "$fail" -eq 0 ] && echo PASS || echo "FAIL（${fail} 项）")"
exit "$fail"
