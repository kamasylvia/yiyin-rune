#!/usr/bin/env bash
# T6c2（T6c 收尾）评审用的机械验证。在 review-t6c.sh 的基础上多三项：
#   yiyin-cli render-text 的输出与第一轮逐字节相同（清单 runs/T6c-raster/render-output.sha256，147 个文件）；
#   yiyin-cli text-geometry 的耗时中位数（Q14）；两个上层对照测试恢复成「读不到配置就失败」。
# 派遣前要先拍快照（四条命令各发一次：安全 hook 会把「cp 与别的命令拼在一起」判成写源码）：
#   uv run python3 .work/rust-migration/tools/protected-files.py snap .work/rust-migration/runs/T6c2-protected-before.txt
#   cp Cargo.toml .work/rust-migration/runs/T6c2-Cargo.toml.before
#   cp Cargo.lock .work/rust-migration/runs/T6c2-Cargo.lock.before
#   find crates -type f \( -name '*.rs' -o -name 'Cargo.toml' \) -exec shasum -a 256 {} + | sort -k2 > .work/rust-migration/runs/T6c2-crates-before.txt
# 结果写到 .work/rust-migration/runs/T6c2-raster/review-run.log，逐夹具的 Rust 输出在同目录 rust/ 下。
# 变量后面紧跟中文或全角符号的一律写成 ${变量}：macOS 自带的 bash 3.2 会把多字节字符并进变量名，在 set -u 下报 unbound variable。
set -uo pipefail

REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
MIG="$REPO/.work/rust-migration"
OUT="$MIG/runs/T6c2-raster"
LOG="$OUT/review-run.log"
mkdir -p "$OUT"
: > "$LOG"
log() { printf '%s\n' "$*" | tee -a "$LOG"; }

cd "$REPO"
bash "$MIG/tools/gates.sh" "$OUT" "/crates/yiyin-core/src/text/raster/" "/crates/yiyin-platform/src/"

log "== 根 Cargo.toml：只允许给 objc2-core-text 加 CTFontManager、给 objc2-core-foundation 加 CFURL 两个 feature =="
diff "$MIG/runs/T6c2-Cargo.toml.before" Cargo.toml > "$OUT/root-cargo.diff" 2>&1
log "ROOT_CARGO_DIFF_EXIT=$?（0 相同，1 有差异；本任务允许有差异，逐行见下）"
cat "$OUT/root-cargo.diff" | tee -a "$LOG"
log "ROOT_CARGO_OTHER_EXIT=$(grep -E '^[<>]' "$OUT/root-cargo.diff" | grep -cE -v 'objc2-core-(text|foundation)')（0 表示差异只落在这两行上）"

log "== Cargo.lock：开了 feature 不应改变锁文件 =="
diff "$MIG/runs/T6c2-Cargo.lock.before" Cargo.lock > "$OUT/cargo-lock.diff" 2>&1
log "CARGO_LOCK_SAME_EXIT=$?（0 相同）"
[ -s "$OUT/cargo-lock.diff" ] && cat "$OUT/cargo-lock.diff" | head -40 | tee -a "$LOG"

log "== 两个上层对照测试不许有「配置不存在就跳过」 =="
for f in crates/yiyin-core/tests/geometry_parity.rs crates/yiyin-core/tests/text_geometry_parity.rs; do
  log "STRICT_${f##*/}_EXIT=$(grep -c 'config_path.is_file()' "$f")（0 表示没有跳过分支）"
done
log "book.rs 行数：$(wc -l < crates/yiyin-core/src/font/book.rs | tr -d ' ')（要求 ≤ 600）"

log "== crate 内的三个对照测试：各自单独再跑一遍并显示输出，确认没有走跳过分支 =="
# 过滤串要用 nextest 里的真名；对不上时 nextest 退出码是 4、一个测试都不跑。
for pair in "MEASURE_PARITY:measure_matches_golden" "TEXT_GEOMETRY_PARITY:text_geometry_parity" "TEXT_RASTER_PARITY:text_raster_parity"; do
  name="${pair%%:*}"
  test_name="${pair#*:}"
  cargo nextest run --all-targets -E "test($test_name)" --success-output immediate > "$OUT/$test_name.log" 2>&1
  log "${name}_EXIT=$?"
  grep -n "跳过\|比较了\|全等\|PingFang\|合成粗体\|图标\|混合\|Summary\|PASS\|FAIL" "$OUT/$test_name.log" | tail -14 | tee -a "$LOG"
done

log "== 独立对照：yiyin-cli render-text 之后逐夹具比较九个用例的全部夹具（四类各按容差；带 T6b 的已知偏差登记表）=="
# 判定口径见 compare-text-layers.py 的说明：混合层分区判定，颜色只在两侧都不透明处卡最大差。
CLI="$REPO/target/release/yiyin-cli"
CASES="default font-chunfeng font-qiantu font-fredericka font-neoneon temp-italic-color temp-center field-sign-custom field-iso-red-big"
KNOWN="$MIG/tasks/T6b/known-deviations.json"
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
    mkdir -p "$rust_out"
    total=$((total + 1))
    if ! "$CLI" render-text --geometry "$gmeta/geometry.json" --config "$MIG/golden-meta/$case/effective-config.json" \
         --exif "$gmeta/exif.json" --font-dir "$REPO/web/assets/font" --logo-dir "$REPO/web/public/logo" \
         --out "$rust_out" > "$rust_out.log" 2>&1; then
      printf '%s/%s CLI_FAIL %s\n' "$case" "$fixture" "$(tail -1 "$rust_out.log" | cut -c1-160)" >> "$SUMMARY"
      continue
    fi
    uv run --with pillow --with numpy python3 "$MIG/tools/compare-text-layers.py" \
      "$MIG/golden/$case/dump/$fixture" "$rust_out" --known "$KNOWN" \
      --json "$rust_out/compare.json" > "$rust_out.compare.log" 2>&1
    code=$?
    [ "$code" -eq 0 ] && passed=$((passed + 1))
    printf '%s/%s EXIT=%s %s\n' "$case" "$fixture" "$code" "$(tail -1 "$rust_out.compare.log")" >> "$SUMMARY"
  done
done
log "TEXT_COMPARE 夹具 ${passed}/${total} 通过（逐夹具结果在 ${SUMMARY}）"
grep -v " EXIT=0 RESULT: PASS$" "$SUMMARY" | tee -a "$LOG"
uv run python3 "$MIG/tools/compare-summary.py" text "$OUT" 2>&1 | tee -a "$LOG"

log "== 输出与第一轮逐字节相同（清单 runs/T6c-raster/render-output.sha256，147 个文件）=="
(cd "$OUT/rust" && shasum -a 256 -c "$MIG/runs/T6c-raster/render-output.sha256" > "$OUT/byte-identity.log" 2>&1)
log "BYTE_IDENTITY_NOT_OK=$(grep -vc ': OK$' "$OUT/byte-identity.log")（0 表示全部相同）；核了 $(wc -l < "$OUT/byte-identity.log" | tr -d ' ') 个文件"
grep -v ': OK$' "$OUT/byte-identity.log" | head -20 | tee -a "$LOG"

log "== Q14：text-geometry 在 default/sony_a7m4_square 上的耗时（新进程 5 次取中位数）=="
uv run python3 - "$CLI" "$MIG/golden-meta/default" <<'PY' 2>&1 | tee -a "$LOG"
import statistics
import subprocess
import sys
import time

cli, case = sys.argv[1], sys.argv[2]
command = [cli, "text-geometry", "--geometry", f"{case}/dump/sony_a7m4_square/geometry.json",
           "--config", f"{case}/effective-config.json", "--exif", f"{case}/dump/sony_a7m4_square/exif.json",
           "--font-dir", "web/assets/font", "--logo-dir", "web/public/logo"]
seconds = []
for _ in range(5):
    start = time.perf_counter()
    proc = subprocess.run(command, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
    seconds.append(time.perf_counter() - start)
    if proc.returncode != 0:
        print(f"text-geometry 退出码 {proc.returncode}：{proc.stderr.decode(errors='replace')[:200]}")
print("五次秒数：" + "，".join(f"{s:.3f}" for s in seconds))
print(f"TEXT_GEOMETRY_MEDIAN={statistics.median(seconds):.3f}（要求 < 1.000）")
PY

bash "$MIG/tools/review-tail.sh" "$OUT" T6c2 tasks/T6c2/omp-report.md
