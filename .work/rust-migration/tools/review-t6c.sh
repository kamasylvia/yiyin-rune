#!/usr/bin/env bash
# T6c 评审用的机械验证：工程门槛、crate 内的三个对照测试（T6a 测量、T6b 几何、T6c 栅格）没有走跳过分支、
# yiyin-cli render-text 对九个用例全部夹具的独立对照、依赖改动范围、改动范围。
# 派遣前要先拍快照（三条命令各发一次：安全 hook 会把「cp 与别的命令拼在一起」判成写源码）：
#   uv run python3 .work/rust-migration/tools/protected-files.py snap .work/rust-migration/runs/T6c-protected-before.txt
#   cp Cargo.toml .work/rust-migration/runs/T6c-Cargo.toml.before
#   cp Cargo.lock .work/rust-migration/runs/T6c-Cargo.lock.before
# 结果写到 .work/rust-migration/runs/T6c-raster/review-run.log，逐夹具的 Rust 输出在同目录 rust/ 下。
# 写脚本时变量后面紧跟中文或全角符号的一律写成 ${变量}：macOS 自带的 bash 3.2 会把多字节字符的头几个字节并进变量名，
# 在 set -u 下报「unbound variable」（2026-12-17 第一轮评审在收尾前因此中断）。
# 第二轮（T6c2）用 review-t6c2.sh；本脚本保留给第一轮的记录。
set -uo pipefail

REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
MIG="$REPO/.work/rust-migration"
OUT="$MIG/runs/T6c-raster"
LOG="$OUT/review-run.log"
mkdir -p "$OUT"
: > "$LOG"
log() { printf '%s\n' "$*" | tee -a "$LOG"; }

cd "$REPO"
bash "$MIG/tools/gates.sh" "$OUT" "/crates/yiyin-core/src/text/raster/" "/crates/yiyin-core/src/text/" "/crates/yiyin-platform/src/"

log "== 根 Cargo.toml：只允许在 [workspace.dependencies] 加 resvg、png、objc2-core-graphics 三行与后者的 feature =="
diff "$MIG/runs/T6c-Cargo.toml.before" Cargo.toml > "$OUT/root-cargo.diff" 2>&1
log "ROOT_CARGO_DIFF_EXIT=$?（0 相同，1 有差异；本任务允许有差异，逐行见下）"
cat "$OUT/root-cargo.diff" | tee -a "$LOG"
log "ROOT_CARGO_EXTRA_EXIT=$(grep -E '^\+[a-zA-Z0-9_-]+ *=' "$OUT/root-cargo.diff" | grep -cvE '^\+(resvg|png|objc2-core-graphics) *=')（0 表示新增的依赖行只有这三个）"
log "ROOT_CARGO_REMOVED_EXIT=$(grep -E '^-' "$OUT/root-cargo.diff" | grep -cvE '^---')（0 表示没有删行）"

log "== Cargo.lock：新依赖会带进新的包，列出名字备查 =="
diff "$MIG/runs/T6c-Cargo.lock.before" Cargo.lock > "$OUT/cargo-lock.diff" 2>&1
log "CARGO_LOCK_DIFF_EXIT=$?（0 相同，1 有差异）"
log "新增的包（普通 diff 格式，新行以 > 开头）：$(grep -E '^> name = ' "$OUT/cargo-lock.diff" | sed 's/^> name = //' | tr '\n' ' ')"
log "消失的包（应为空；不为空说明已有依赖被换了版本）：$(grep -E '^< ' "$OUT/cargo-lock.diff" | tr '\n' ' ')"

log "== crate 内的三个对照测试：各自单独再跑一遍并显示输出，确认没有走跳过分支 =="
# 测试名要用 nextest 里的真名（measure_parity.rs 里的测试函数叫 measure_matches_golden；过滤串对不上时 nextest 退出码是 4、一个测试都不跑）。
for pair in "MEASURE_PARITY:measure_matches_golden" "TEXT_GEOMETRY_PARITY:text_geometry_parity" "TEXT_RASTER_PARITY:text_raster_parity"; do
  name="${pair%%:*}"
  test_name="${pair#*:}"
  cargo nextest run --all-targets -E "test($test_name)" --success-output immediate > "$OUT/$test_name.log" 2>&1
  log "${name}_EXIT=$?"
  grep -n "跳过\|比较了\|全等\|PingFang\|合成粗体\|图标\|Summary\|PASS\|FAIL" "$OUT/$test_name.log" | tail -14 | tee -a "$LOG"
done

log "== 独立对照：yiyin-cli render-text 之后逐夹具比较九个用例的全部夹具（按图层类别给容差；带 T6b 的已知偏差登记表 tasks/T6b/known-deviations.json）=="
# 每个夹具起一个 CLI 进程，进程首次用 PingFang 要等 2 到 4 秒（GOAL-STATE 的 Q14），这段要跑几分钟，属预期。
# 登记表里带位置影响的条目（x、w）所在的层不计入判定，只要整层交并比 ≥ 0.80；登记了却不再有差值的条目算过期，判失败。
CLI="$REPO/target/release/yiyin-cli"
CASES="default font-chunfeng font-qiantu font-fredericka font-neoneon temp-italic-color temp-center field-sign-custom field-iso-red-big"
SUMMARY="$OUT/text-compare.summary"
: > "$SUMMARY"
total=0
passed=0
for case in $CASES; do
  if [ ! -d "$MIG/golden-meta/$case/dump" ]; then
    log "CASE_MISSING $case"
    continue
  fi
  for gmeta in "$MIG/golden-meta/$case"/dump/*/; do
    fixture="$(basename "$gmeta")"
    rust_out="$OUT/rust/$case/$fixture"
    mkdir -p "$(dirname "$rust_out")"
    total=$((total + 1))
    if ! "$CLI" render-text --geometry "$gmeta/geometry.json" --config "$MIG/golden-meta/$case/effective-config.json" \
         --exif "$gmeta/exif.json" --font-dir "$REPO/web/assets/font" --logo-dir "$REPO/web/public/logo" \
         --out "$rust_out" > "$rust_out.log" 2>&1; then
      printf '%s/%s CLI_FAIL %s\n' "$case" "$fixture" "$(tail -1 "$rust_out.log" | cut -c1-160)" >> "$SUMMARY"
      continue
    fi
    uv run --with pillow --with numpy python3 "$MIG/tools/compare-text-layers.py" \
      "$MIG/golden/$case/dump/$fixture" "$rust_out" --known "$MIG/tasks/T6b/known-deviations.json" \
      --json "$rust_out/compare.json" > "$rust_out.compare.log" 2>&1
    code=$?
    [ "$code" -eq 0 ] && passed=$((passed + 1))
    printf '%s/%s EXIT=%s %s\n' "$case" "$fixture" "$code" "$(tail -1 "$rust_out.compare.log")" >> "$SUMMARY"
  done
done
log "TEXT_COMPARE 夹具 ${passed}/${total} 通过（九个用例的夹具数见上；逐夹具结果在 ${SUMMARY}）"
grep -v " EXIT=0 RESULT: PASS$" "$SUMMARY" | tee -a "$LOG"
uv run python3 "$MIG/tools/compare-summary.py" text "$OUT" 2>&1 | tee -a "$LOG"

bash "$MIG/tools/review-tail.sh" "$OUT" T6c tasks/T6c/omp-report.md
