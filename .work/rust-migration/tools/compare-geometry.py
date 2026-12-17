#!/usr/bin/env python3
"""用黄金语料的 ``geometry.json`` 逐个检验 Rust 的布局计算（T5 的独立对照）。

对 ``golden-meta/`` 下每个用例的每个夹具运行::

    yiyin-cli layout --geometry <geometry.json> --config <effective-config.json>

再把输出的布局与转储比较：``reset``、``bg``、``contentHeight``、``main``、每个文字图层的 ``left``/``top``/``w``/``h``、
``mask`` 的九个几何字段。数值误差不超过 0.01，``mask.rate`` 不超过 1e-9。

与 crate 内的 ``geometry_parity.rs`` 相互独立：这里不经过任务执行者写的测试代码，直接比产品函数的输出。

用法::

    uv run python3 compare-geometry.py [--cli target/release/yiyin-cli] [--meta <golden-meta>] [--only a,b] [--json 输出路径]

退出码：全部一致 0，否则 1；CLI 不存在或执行失败 2；一个夹具都没比到也算失败，不许空集合通过。
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

MIGRATION_DIR = Path(__file__).resolve().parent.parent
TOLERANCE = 0.01
RATE_TOLERANCE = 1e-9
PATHS = [
    "reset.resetW", "reset.resetH",
    "bg.w", "bg.h",
    "contentHeight",
    "main.left", "main.top", "main.w", "main.h",
    "mask.canvasWidth", "mask.canvasHeight", "mask.rate",
    "mask.rectX", "mask.rectY", "mask.rectWidth", "mask.rectHeight", "mask.cornerRadius", "mask.blur",
]
TEXT_KEYS = ("left", "top", "w", "h")


def get(data, path: str):
    """按 ``a.b[0].c`` 形式的路径取值，取不到返回 ``None``。"""
    for key in path.split("."):
        indexed = re.fullmatch(r"(\w+)\[(\d+)\]", key)
        if indexed:
            items = data.get(indexed.group(1)) if isinstance(data, dict) else None
            data = items[int(indexed.group(2))] if isinstance(items, list) and int(indexed.group(2)) < len(items) else None
        else:
            data = data.get(key) if isinstance(data, dict) else None
    return data


def is_number(value) -> bool:
    """转储与输出里的数值是 int 或 float；bool 是 int 的子类，要排除。"""
    return isinstance(value, (int, float)) and not isinstance(value, bool)


def compare(golden: dict, rust: dict) -> list[dict]:
    """返回差异清单，每项含字段路径、转储值、Rust 值。"""
    diffs: list[dict] = []
    g_texts, r_texts = golden.get("texts") or [], rust.get("texts") or []
    if len(g_texts) != len(r_texts):
        diffs.append({"path": "texts.count", "golden": len(g_texts), "rust": len(r_texts)})
    paths = [*PATHS, *(f"texts[{index}].{key}" for index in range(min(len(g_texts), len(r_texts))) for key in TEXT_KEYS)]
    for path in paths:
        g_value, r_value = get(golden, path), get(rust, path)
        if is_number(g_value) and is_number(r_value):
            tolerance = RATE_TOLERANCE if path == "mask.rate" else TOLERANCE
            if abs(g_value - r_value) > tolerance:
                diffs.append({"path": path, "golden": g_value, "rust": r_value})
        elif g_value != r_value:
            diffs.append({"path": path, "golden": g_value, "rust": r_value})
    return diffs


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--cli", type=Path, default=MIGRATION_DIR.parents[1] / "target" / "release" / "yiyin-cli")
    parser.add_argument("--meta", type=Path, default=MIGRATION_DIR / "golden-meta")
    parser.add_argument("--only", default="", help="只跑这些用例，逗号分隔")
    parser.add_argument("--json", type=Path)
    args = parser.parse_args()
    if not args.cli.exists():
        print(f"找不到 {args.cli}，先 cargo build --release --locked", file=sys.stderr)
        return 2
    wanted = {name for name in args.only.split(",") if name}

    rows: list[dict] = []
    for geometry_path in sorted(args.meta.glob("*/dump/*/geometry.json")):
        case_dir = geometry_path.parents[2]
        case_id, fixture = case_dir.name, geometry_path.parent.name
        if wanted and case_id not in wanted:
            continue
        config_path = case_dir / "effective-config.json"
        if not config_path.exists():
            print(f"{case_id}/{fixture}：用例目录下没有 effective-config.json，跳过", file=sys.stderr)
            continue
        golden = json.loads(geometry_path.read_text(encoding="utf-8"))
        proc = subprocess.run([str(args.cli), "layout", "--geometry", str(geometry_path), "--config", str(config_path)],
                              capture_output=True, text=True, timeout=120)
        if proc.returncode != 0:
            print(f"{case_id}/{fixture}：yiyin-cli layout 退出码 {proc.returncode}: {proc.stderr.strip()[:300]}", file=sys.stderr)
            return 2
        diffs = compare(golden, json.loads(proc.stdout))
        rows.append({"case": case_id, "fixture": fixture, "passed": not diffs, "diffs": diffs})

    by_case: dict[str, list[dict]] = {}
    for row in rows:
        by_case.setdefault(row["case"], []).append(row)
    for case_id, items in sorted(by_case.items()):
        bad = [row for row in items if not row["passed"]]
        print(f"{case_id:22s} {len(items) - len(bad)}/{len(items)} 全等")
        for row in bad:
            for diff in row["diffs"][:6]:
                print(f"    {row['fixture']}  {diff['path']}: 转储 {diff['golden']!r} | Rust {diff['rust']!r}")
            if len(row["diffs"]) > 6:
                print(f"    {row['fixture']}  ……另有 {len(row['diffs']) - 6} 处")
    failed = sum(1 for row in rows if not row["passed"])
    print(f"合计：{len(rows) - failed}/{len(rows)} 个夹具实例全等")
    if args.json:
        args.json.parent.mkdir(parents=True, exist_ok=True)
        args.json.write_text(json.dumps(rows, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print("RESULT:", "PASS" if rows and not failed else "FAIL")
    return 0 if rows and not failed else 1


if __name__ == "__main__":
    sys.exit(main())
