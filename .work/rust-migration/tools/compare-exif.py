#!/usr/bin/env python3
"""比较遗留版与 Rust 版读出的 EXIF（T4 对照）。

遗留侧读黄金语料里各夹具的 ``exif.json``（14 个字段的字符串，全空时为 ``null``）；
Rust 侧对同一张图运行 ``yiyin-cli exif <图片>``，它对每张图输出一行同形的 JSON。

用法::

    uv run python3 compare-exif.py --golden <黄金用例目录> --images <图片所在目录> [--golden ... --images ...] \\
        [--cli target/release/yiyin-cli] [--json 输出路径]

``--golden`` 与 ``--images`` 成对出现，可以给多对：先是黄金语料的 ``default`` 用例配夹具目录，
再是评审人用矩阵图跑出来的遗留输出配矩阵图目录。

有意偏离登记在 ``.work/rust-migration/parity-allowlist.json`` 的 ``exif_fields`` 里：
只有当两边的值恰好等于登记的那一对时才豁免，豁免项单独列出，不计入达标。

退出码：零差异 0，否则 1；CLI 不存在或对某张图执行失败时返回 2。
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

MIGRATION_DIR = Path(__file__).resolve().parent.parent
ALLOWLIST = MIGRATION_DIR / "parity-allowlist.json"
FIELDS = [
    "Make", "Model", "LensMake", "LensModel", "FNumber", "ISO", "FocalLength", "FocalLengthIn35mmFormat",
    "ExposureTime", "DateTimeOriginal", "ExposureCompensation", "WhiteBalance", "ExposureProgram", "MeteringMode",
]


def load_allowlist() -> dict:
    if ALLOWLIST.exists():
        return json.loads(ALLOWLIST.read_text(encoding="utf-8")).get("exif_fields") or {}
    return {}


def find_image(images_dir: Path, fixture: str) -> Path | None:
    for ext in (".jpg", ".jpeg", ".png", ".webp"):
        candidate = images_dir / f"{fixture}{ext}"
        if candidate.exists():
            return candidate
    return None


def run_cli(cli: Path, images: list[Path]) -> list[dict | None]:
    proc = subprocess.run([str(cli), "exif", *map(str, images)], capture_output=True, text=True, timeout=600)
    if proc.returncode != 0:
        raise RuntimeError(f"yiyin-cli exif 退出码 {proc.returncode}: {proc.stderr.strip()[:400]}")
    lines = [line for line in proc.stdout.splitlines() if line.strip()]
    if len(lines) != len(images):
        raise RuntimeError(f"yiyin-cli exif 输出 {len(lines)} 行，预期 {len(images)} 行")
    return [json.loads(line) for line in lines]


def entries_for(allow: dict, key: str) -> list[dict]:
    """豁免表里一个字段的条目：单个对象，或对象数组。"""
    entry = allow.get(key)
    if entry is None:
        return []
    return entry if isinstance(entry, list) else [entry]


def compare_one(golden, rust, allow: dict, fixture: str = "") -> tuple[list[dict], list[dict]]:
    """返回（差异清单，豁免清单）。两侧都是 ``None`` 视为一致。

    条目带 ``fixtures`` 时只对这些图生效，别处出现同样的一对值照常报错。
    """
    diffs: list[dict] = []
    waived: list[dict] = []
    if golden is None or rust is None:
        if golden is not rust:
            diffs.append({"key": "<整体>", "golden": golden, "rust": rust})
        return diffs, waived
    for key in FIELDS:
        g_value, r_value = golden.get(key), rust.get(key)
        if g_value == r_value:
            continue
        scoped = [entry for entry in entries_for(allow, key)
                  if entry.get("golden") == g_value and entry.get("rust") == r_value
                  and (not entry.get("fixtures") or fixture in entry["fixtures"])]
        if scoped:
            waived.append({"key": key, "golden": g_value, "rust": r_value, "reason": scoped[0].get("reason", "")})
            continue
        diffs.append({"key": key, "golden": g_value, "rust": r_value})
    extra = sorted(set(rust) - set(FIELDS))
    if extra:
        diffs.append({"key": "<多余键>", "rust": extra})
    return diffs, waived


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--golden", type=Path, action="append", default=[], help="黄金用例目录，其下有 dump/<夹具>/exif.json")
    parser.add_argument("--images", type=Path, action="append", default=[], help="与 --golden 成对的图片目录")
    parser.add_argument("--cli", type=Path, default=MIGRATION_DIR.parents[1] / "target" / "release" / "yiyin-cli")
    parser.add_argument("--json", type=Path)
    args = parser.parse_args()
    if len(args.golden) != len(args.images) or not args.golden:
        parser.error("--golden 与 --images 要成对出现，至少一对")
    if not args.cli.exists():
        print(f"找不到 {args.cli}，先 cargo build --release --locked", file=sys.stderr)
        return 2

    allow = load_allowlist()
    rows: list[dict] = []
    for golden_dir, images_dir in zip(args.golden, args.images):
        fixtures = sorted(path.name for path in (golden_dir / "dump").iterdir() if path.is_dir())
        images = []
        for fixture in fixtures:
            image = find_image(images_dir, fixture)
            if image is None:
                print(f"找不到 {fixture} 的图片（在 {images_dir}）", file=sys.stderr)
                return 2
            images.append(image)
        try:
            rust_values = run_cli(args.cli, images)
        except RuntimeError as error:
            print(error, file=sys.stderr)
            return 2
        for fixture, image, rust in zip(fixtures, images, rust_values):
            golden_path = golden_dir / "dump" / fixture / "exif.json"
            if not golden_path.exists():
                rows.append({"source": golden_dir.name, "fixture": fixture, "image": str(image), "passed": False,
                             "no_golden": True, "diffs": [], "waived": []})
                continue
            golden = json.loads(golden_path.read_text(encoding="utf-8"))
            diffs, waived = compare_one(golden, rust, allow, fixture)
            rows.append({"source": golden_dir.name, "fixture": fixture, "image": str(image),
                         "passed": not diffs, "diffs": diffs, "waived": waived})

    failed = [row for row in rows if not row["passed"]]
    no_golden = sum(1 for row in failed if row.get("no_golden"))
    waived = sum(len(row["waived"]) for row in rows)
    for row in rows:
        if row.get("no_golden"):
            tag = "NOGOLDEN"
        else:
            tag = "PASS" if row["passed"] else "FAIL"
        print(f"{row['source']:16s} {row['fixture']:28s} {tag}")
        for diff in row["diffs"]:
            print(f"    {diff['key']}: 遗留 {diff['golden']!r} | Rust {diff['rust']!r}")
        for entry in row["waived"]:
            print(f"    豁免 {entry['key']}: 遗留 {entry['golden']!r} → Rust {entry['rust']!r}（{entry['reason']}）")
    print(f"合计：{len(rows) - len(failed)}/{len(rows)} 张图零差异，豁免 {waived} 项，遗留侧无转储 {no_golden} 张")
    if args.json:
        args.json.parent.mkdir(parents=True, exist_ok=True)
        args.json.write_text(json.dumps(rows, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print("RESULT:", "PASS" if not failed else "FAIL")
    return 0 if not failed else 1


if __name__ == "__main__":
    sys.exit(main())
