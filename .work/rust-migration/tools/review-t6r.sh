#!/usr/bin/env bash
# T6r（退役像素对照，建立自回归冻结）评审用的机械验证：
#   1. 工程门槛七项加分支覆盖率（看 crates/framing-core/src/ 全部）；
#   2. 退掉的与新增的：像素对照测试不在了，tests 下没有读 golden/ 的，冻结测试与清单在；
#   3. 冻结测试正反两向：正向通过并打印「冻结一致」；反向把清单里一行的哈希改掉，必须失败并点名那一层，跑完还原；
#   4. 独立对照：yiyin-cli render-text 的 147 个文件与 T6c3 评审时的清单逐字节相同；
#   5. 根 Cargo.toml 只多一行 sha2，Cargo.lock 多出的包只有 sha2 与它的依赖；
#   6. 收尾检查（改动范围、报告在盘、行数上限、unwrap/expect）。
# 派遣前要先拍快照（四条命令各发一次：安全 hook 会把「cp 与别的命令拼在一起」判成写源码）：
#   uv run python3 .work/rust-migration/tools/protected-files.py snap .work/rust-migration/runs/T6r-protected-before.txt
#   cp Cargo.toml .work/rust-migration/runs/T6r-Cargo.toml.before
#   cp Cargo.lock .work/rust-migration/runs/T6r-Cargo.lock.before
#   find crates -type f \( -name '*.rs' -o -name 'Cargo.toml' \) -print0 | sort -z | xargs -0 shasum -a 256 > .work/rust-migration/runs/T6r-crates-before.txt
# 结果写到 .work/rust-migration/runs/T6r-retire/review-run.log。
# 变量后面紧跟中文或全角符号的一律写成 ${变量}：macOS 自带的 bash 3.2 会把多字节字符并进变量名，在 set -u 下报 unbound variable。
set -uo pipefail

REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
MIG="$REPO/.work/rust-migration"
OUT="$MIG/runs/T6r-retire"
LOG="$OUT/review-run.log"
MANIFEST="$MIG/golden-rust/text-layers.sha256"
CASES="default font-chunfeng font-qiantu font-fredericka font-neoneon temp-italic-color temp-center field-sign-custom field-iso-red-big"
mkdir -p "$OUT"
: > "$LOG"
log() { printf '%s\n' "$*" | tee -a "$LOG"; }

cd "$REPO"
bash "$MIG/tools/gates.sh" "$OUT" "/crates/framing-core/src/"

log "== 退掉的与新增的 =="
log "PARITY_TEST_FILES=$(find crates -name 'text_raster_parity.rs' | wc -l | tr -d ' ')（要求 0）"
log "GOLDEN_PIXEL_REFS=$(grep -rn 'golden/' crates/framing-core/tests 2>/dev/null | wc -l | tr -d ' ')（要求 0）"
log "FREEZE_TEST_FILES=$(find crates -name 'text_raster_freeze.rs' | wc -l | tr -d ' ')（要求 1）"
if [ -s "${MANIFEST}" ]; then
  log "MANIFEST_LINES=$(grep -vc '^#' "${MANIFEST}")（要求 95）；注释 $(grep -c '^#' "${MANIFEST}") 行"
  if grep -v '^#' "${MANIFEST}" | awk '{print $3}' | LC_ALL=C sort -c > /dev/null 2>&1; then
    log "MANIFEST_SORTED=yes"
  else
    log "MANIFEST_SORTED=no（要求 yes：按路径排序）"
  fi
else
  log "MANIFEST_MISSING ${MANIFEST}"
fi

log "== 冻结测试：正向 =="
cargo nextest run --all-targets -E 'test(text_raster_freeze)' --success-output immediate > "$OUT/freeze-positive.log" 2>&1
log "FREEZE_POSITIVE_EXIT=$?"
grep -n '冻结一致\|已重冻结\|Summary' "$OUT/freeze-positive.log" | tail -4 | tee -a "$LOG"

log "== 冻结测试：反向（把清单里第一条记录的哈希改成 64 个 0，必须失败并点名那一层）=="
cp "${MANIFEST}" "$OUT/text-layers.sha256.bak"
uv run python3 - "${MANIFEST}" <<'PY' 2>&1 | tee -a "$LOG"
import sys

path = sys.argv[1]
with open(path, encoding="utf-8") as handle:
    lines = handle.readlines()
for index, line in enumerate(lines):
    if not line.startswith("#"):
        print(f"改掉这一行：{line.strip()}")
        lines[index] = "0" * 64 + line[64:]
        break
with open(path, "w", encoding="utf-8") as handle:
    handle.writelines(lines)
PY
cargo nextest run --all-targets -E 'test(text_raster_freeze)' > "$OUT/freeze-negative.log" 2>&1
log "FREEZE_NEGATIVE_EXIT=$?（要求不是 0）"
grep -n '不同\|缺\|多\|FAIL\|panicked' "$OUT/freeze-negative.log" | head -8 | tee -a "$LOG"
cp "$OUT/text-layers.sha256.bak" "${MANIFEST}"
if cmp -s "$OUT/text-layers.sha256.bak" "${MANIFEST}"; then log "MANIFEST_RESTORED=yes"; else log "MANIFEST_RESTORED=no（清单没有还原，评审人要手工处理）"; fi

log "== 独立对照：render-text 的输出与 T6c3 评审时的清单逐字节相同（147 个文件）=="
CLI="$REPO/target/release/yiyin-cli"
rm -rf "$OUT/rust"
mkdir -p "$OUT/rust"
cli_fail=0
for case in $CASES; do
  if [ ! -d "$MIG/golden-meta/$case/dump" ]; then
    log "CASE_MISSING $case"
    continue
  fi
  for fixture_dir in "$MIG/golden-meta/$case"/dump/*/; do
    fixture="$(basename "$fixture_dir")"
    rust_out="$OUT/rust/$case/$fixture"
    mkdir -p "$rust_out"
    if ! "$CLI" render-text --geometry "$fixture_dir/geometry.json" --config "$MIG/golden-meta/$case/effective-config.json" \
         --exif "$fixture_dir/exif.json" --font-dir "$REPO/web/assets/font" --logo-dir "$REPO/web/public/logo" \
         --out "$rust_out" > "$rust_out.log" 2>&1; then
      cli_fail=$((cli_fail + 1))
      log "CLI_FAIL $case/$fixture：$(tail -1 "$rust_out.log" | cut -c1-160)"
    fi
  done
done
log "CLI_FAIL_COUNT=${cli_fail}（要求 0）"
(cd "$OUT/rust" && shasum -a 256 -c "$MIG/runs/T6c-raster/render-output.sha256" > "$OUT/byte-identity.log" 2>&1)
log "BYTE_IDENTITY_NOT_OK=$(grep -vc ': OK$' "$OUT/byte-identity.log")（0 表示全部相同）；核了 $(wc -l < "$OUT/byte-identity.log" | tr -d ' ') 个文件（要求 147）"
grep -v ': OK$' "$OUT/byte-identity.log" | head -20 | tee -a "$LOG"

log "== 根 Cargo.toml：只多一行 sha2 =="
diff "$MIG/runs/T6r-Cargo.toml.before" Cargo.toml 2>&1 | tee -a "$LOG"
log "ROOT_CARGO_DIFF_LINES=$(diff "$MIG/runs/T6r-Cargo.toml.before" Cargo.toml 2>/dev/null | grep -c '^[<>]')（要求 1）"

log "== Cargo.lock 多出的包 =="
diff "$MIG/runs/T6r-Cargo.lock.before" Cargo.lock | grep '^> name = ' | tee -a "$LOG"
log "LOCK_REMOVED_LINES=$(diff "$MIG/runs/T6r-Cargo.lock.before" Cargo.lock | grep -c '^<')（要求 0：原有的条目一行都没少）"

bash "$MIG/tools/review-tail.sh" "$OUT" T6r tasks/T6r/omp-report.md golden-rust/text-layers.sha256
