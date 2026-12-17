#!/usr/bin/env python3
"""用黄金几何逐个夹具检验 Rust 的文字分段与图层几何（T6b 的独立对照）。

对 ``golden-meta/`` 下每个用例的每个夹具运行::

    yiyin-cli text-geometry --geometry <geometry.json> --config <effective-config.json> --exif <exif.json> \
        --font-dir <web/assets/font> --logo-dir <web/public/logo>

再与转储里的 ``texts`` 逐项比较：图层的 ``left``、``top``、``w``、``h``；每段的 ``type``、``value``、``src``（只比文件名，
转储里的目录是遗留运行时的绝对路径）、``x``、``y``、``w``、``h``、``font``、``color``。字符串逐字相同；数值要求精确相等，
差值不超过 ``--tolerance``（缺省 1e-9）的记成「近似」，算过但要列出来。

与 crate 内的 ``text_geometry_parity.rs`` 相互独立：这里不经过任务执行者写的测试代码，直接比产品函数的输出。

已知偏差登记表（``--known``，JSON，形如 ``tasks/T6b/known-deviations.json``）：``entries`` 里每条写 ``case``、
``fixture``、``layer``、``segment``（图层级的字段写 ``null``）、``field``、``max_delta``。差异与某一条对上、且差值不超过
``max_delta`` 时算「已知」；对不上任何条目的差异照旧判失败；登记了却不再出现的条目算「过期」，同样判失败——偏差修好之后
必须回登记表销账，登记表不能变成无人过问的白名单。

用法::

    uv run python3 compare-text-geometry.py [--cli target/release/yiyin-cli] [--meta <golden-meta>]
        [--font-dir web/assets/font] [--logo-dir web/public/logo] [--only a,b] [--tolerance 1e-9]
        [--known tasks/T6b/known-deviations.json] [--json 输出路径]

退出码：全部达标 0，否则 1；CLI 不存在或执行失败 2；一个夹具都没比到也算失败，不许空集合通过。
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
MIGRATION_DIR = Path(__file__).resolve().parent.parent
LAYER_KEYS = ("left", "top", "w", "h")
SEG_STRINGS = ("type", "value", "font", "color")
SEG_NUMBERS = ("x", "y", "w", "h")
DIFF_PATH = re.compile(r"^texts\[(\d+)\](?:\.segments\[(\d+)\])?\.(left|top|w|h|x|y|type|value|font|color|src)$")


def is_number(value) -> bool:
    """转储与输出里的数值是 int 或 float；bool 是 int 的子类，要排除。"""
    return isinstance(value, (int, float)) and not isinstance(value, bool)


def basename(src) -> str:
    """转储里的 ``src`` 是 ``file://`` 加绝对路径，只留文件名。"""
    return str(src).rsplit("/", 1)[-1] if src else ""


def load_known(path: Path | None) -> list[dict]:
    """读已知偏差登记表；没给路径就是空表。条目缺字段时直接报错，不猜。"""
    if path is None:
        return []
    entries = json.loads(path.read_text(encoding="utf-8")).get("entries")
    if not isinstance(entries, list):
        raise SystemExit(f"{path} 里应有 entries 数组")
    for entry in entries:
        if not isinstance(entry, dict) or not all(
            key in entry for key in ("case", "fixture", "layer", "segment", "field", "max_delta")
        ):
            raise SystemExit(f"{path} 的条目缺字段：{entry!r}")
    return entries


def split_known(
    diffs: list[dict], case: str, fixture: str, known: list[dict], matched: set[int]
) -> tuple[list[dict], list[dict]]:
    """把一个夹具的差异分成（已知，意外）。对上的登记条目把下标记进 ``matched``，供之后找过期条目。"""
    registered: list[dict] = []
    unexpected: list[dict] = []
    for diff in diffs:
        hit = None
        parsed = DIFF_PATH.match(str(diff["path"]))
        if parsed is not None and is_number(diff["golden"]) and is_number(diff["rust"]):
            layer = int(parsed.group(1))
            segment = int(parsed.group(2)) if parsed.group(2) is not None else None
            gap = abs(diff["golden"] - diff["rust"])
            for index, entry in enumerate(known):
                entry_segment = None if entry["segment"] is None else int(entry["segment"])
                same_spot = (entry["case"], entry["fixture"], int(entry["layer"]), entry_segment, entry["field"]) == (
                    case, fixture, layer, segment, parsed.group(3)
                )
                if same_spot and gap <= float(entry["max_delta"]):
                    hit = index
                    break
        if hit is None:
            unexpected.append(diff)
        else:
            matched.add(hit)
            registered.append(diff)
    return registered, unexpected


def compare_texts(golden_texts: list, rust_texts: list, tolerance: float) -> tuple[list[dict], list[dict]]:
    """返回（差异清单，近似清单）。差异让夹具不通过；近似只是提示。"""
    diffs: list[dict] = []
    near: list[dict] = []
    if len(golden_texts) != len(rust_texts):
        diffs.append({"path": "texts.count", "golden": len(golden_texts), "rust": len(rust_texts)})
    for i, (gold, ours) in enumerate(zip(golden_texts, rust_texts)):
        for key in LAYER_KEYS:
            if gold.get(key) != ours.get(key):
                diffs.append({"path": f"texts[{i}].{key}", "golden": gold.get(key), "rust": ours.get(key)})
        gold_segs, rust_segs = gold.get("segments") or [], ours.get("segments") or []
        if len(gold_segs) != len(rust_segs):
            diffs.append({"path": f"texts[{i}].segments.count", "golden": len(gold_segs), "rust": len(rust_segs)})
        for j, (g_seg, r_seg) in enumerate(zip(gold_segs, rust_segs)):
            for key in SEG_STRINGS:
                if g_seg.get(key) != r_seg.get(key):
                    diffs.append({"path": f"texts[{i}].segments[{j}].{key}", "golden": g_seg.get(key), "rust": r_seg.get(key)})
            if basename(g_seg.get("src")) != basename(r_seg.get("src")):
                diffs.append({"path": f"texts[{i}].segments[{j}].src", "golden": basename(g_seg.get("src")), "rust": basename(r_seg.get("src"))})
            for key in SEG_NUMBERS:
                g_value, r_value = g_seg.get(key), r_seg.get(key)
                if is_number(g_value) and is_number(r_value):
                    gap = abs(g_value - r_value)
                    if gap > tolerance:
                        diffs.append({"path": f"texts[{i}].segments[{j}].{key}", "golden": g_value, "rust": r_value})
                    elif gap > 0:
                        near.append({"path": f"texts[{i}].segments[{j}].{key}", "gap": gap})
                elif g_value != r_value:
                    diffs.append({"path": f"texts[{i}].segments[{j}].{key}", "golden": g_value, "rust": r_value})
    return diffs, near


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--cli", type=Path, default=REPO / "target" / "release" / "yiyin-cli")
    parser.add_argument("--meta", type=Path, default=MIGRATION_DIR / "golden-meta")
    parser.add_argument("--font-dir", type=Path, default=REPO / "web" / "assets" / "font")
    parser.add_argument("--logo-dir", type=Path, default=REPO / "web" / "public" / "logo")
    parser.add_argument("--only", default="", help="只跑这些用例，逗号分隔")
    parser.add_argument("--tolerance", type=float, default=1e-9)
    parser.add_argument("--known", type=Path, help="已知偏差登记表（JSON）；不给就任何差异都算失败")
    parser.add_argument("--json", type=Path)
    args = parser.parse_args()
    if not args.cli.exists():
        print(f"找不到 {args.cli}，先 cargo build --release --locked", file=sys.stderr)
        return 2
    wanted = {name for name in args.only.split(",") if name}
    known = load_known(args.known)
    matched: set[int] = set()

    rows: list[dict] = []
    for geometry_path in sorted(args.meta.glob("*/dump/*/geometry.json")):
        case_dir = geometry_path.parents[2]
        case_id, fixture = case_dir.name, geometry_path.parent.name
        if wanted and case_id not in wanted:
            continue
        config_path, exif_path = case_dir / "effective-config.json", geometry_path.parent / "exif.json"
        missing = [path.name for path in (config_path, exif_path) if not path.exists()]
        if missing:
            print(f"{case_id}/{fixture}：缺少 {'、'.join(missing)}，跳过", file=sys.stderr)
            continue
        golden = json.loads(geometry_path.read_text(encoding="utf-8"))
        command = [str(args.cli), "text-geometry", "--geometry", str(geometry_path), "--config", str(config_path),
                   "--exif", str(exif_path), "--font-dir", str(args.font_dir), "--logo-dir", str(args.logo_dir)]
        proc = subprocess.run(command, capture_output=True, text=True, timeout=300)
        if proc.returncode != 0:
            print(f"{case_id}/{fixture}：yiyin-cli text-geometry 退出码 {proc.returncode}: {proc.stderr.strip()[:300]}", file=sys.stderr)
            return 2
        try:
            rust = json.loads(proc.stdout)["texts"]
        except (ValueError, KeyError, TypeError) as error:
            print(f"{case_id}/{fixture}：输出不是约定的格式（{{\"texts\": [...]}}）: {error}；开头是 {proc.stdout[:200]!r}", file=sys.stderr)
            return 2
        golden_texts = golden.get("texts") or []
        diffs, near = compare_texts(golden_texts, rust, args.tolerance)
        registered, unexpected = split_known(diffs, case_id, fixture, known, matched)
        rows.append({"case": case_id, "fixture": fixture, "passed": not unexpected, "layers": len(golden_texts),
                     "segments": sum(len(text.get("segments") or []) for text in golden_texts),
                     "diffs": unexpected, "known": registered, "near": near})

    by_case: dict[str, list[dict]] = {}
    for row in rows:
        by_case.setdefault(row["case"], []).append(row)
    failed_rows = [row for row in rows if not row["passed"]]
    layers = sum(row["layers"] for row in rows)
    segments = sum(row["segments"] for row in rows)
    layer_diffs = sum(1 for row in failed_rows for diff in row["diffs"] if "].segments[" not in diff["path"])
    seg_diffs = sum(1 for row in failed_rows for diff in row["diffs"] if "].segments[" in diff["path"])
    nears = sum(len(row["near"]) for row in rows)
    known_total = sum(len(row["known"]) for row in rows)
    for case_id, items in sorted(by_case.items()):
        bad = [row for row in items if not row["passed"]]
        registered = sum(len(row["known"]) for row in items)
        line = f"{case_id:22s} {len(items) - len(bad)}/{len(items)} 个夹具全等"
        print(line + (f"（另有登记的已知偏差 {registered} 处）" if registered else ""))
        for row in bad:
            for diff in row["diffs"][:4]:
                print(f"    {row['fixture']}  {diff['path']}: 转储 {diff['golden']!r} | Rust {diff['rust']!r}")
            if len(row["diffs"]) > 4:
                print(f"    {row['fixture']}  ……另有 {len(row['diffs']) - 4} 处")
    print(f"合计：{len(rows) - len(failed_rows)}/{len(rows)} 个夹具全等；图层 {layers - layer_diffs}/{layers} 项全等，"
          f"段 {segments - seg_diffs}/{segments} 项全等；近似（差不超过 {args.tolerance:g}）{nears} 处；"
          f"登记的已知偏差 {known_total} 处")
    stale = [index for index in range(len(known)) if index not in matched]
    for index in stale:
        print(f"过期的登记条目（差异已消失，请回登记表销账）：{known[index]!r}")
    if args.json:
        args.json.parent.mkdir(parents=True, exist_ok=True)
        args.json.write_text(json.dumps(rows, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    ok = rows and not failed_rows and not stale
    print("RESULT:", "PASS" if ok else "FAIL")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
