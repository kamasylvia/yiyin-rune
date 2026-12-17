#!/usr/bin/env python3
"""用 ``measureText`` 黄金表逐对检验 Rust 的文字测量（T6a 的独立对照）。

对 ``tasks/T6/measure-inputs.json`` 里的每一对（CSS font 字符串, 文本, ``system_fallback`` 标记）运行::

    yiyin-cli measure --font-dir <web/assets/font> --inputs tasks/T6/measure-inputs.json

再把输出的 ``out`` 与 ``tasks/T6/measure-golden.json`` 逐项比较五个量：``width``、``left``、``right``、
``ascent``、``descent``。通过标准与 ``tasks/T6a-measure.md`` 一致：

- ``width``：与黄金逐位相同（两个双精度数相等；黄金值是 float32 的精确值）。只有输入里标了
  ``system_fallback: true`` 的对（字素簇要交给系统字体的）按 0.01 的容差，因为系统字面的缺省宽度
  在 16.16 定点上可能与 Blink 差 1 个单位；
- 墨迹框四个量：差不超过 0.01。例外是合成粗体的字面（四个内置字体在 ``bold`` 下），tiny-skia 的描边器
  与 Skia 对偏移曲线的逼近方式不同，按 0.25 验收，并单独报出最大差。

``system_fallback`` 标记由 ``tools/make-measure-golden.py`` 按 Blink 的字面分配规则算出，不靠文本特判。

与 crate 内的 ``measure_parity.rs`` 相互独立：这里不经过任务执行者写的测试代码，直接比产品函数的输出。

用法::

    uv run python3 compare-measure.py [--cli target/release/yiyin-cli] [--font-dir web/assets/font]
        [--task-dir tasks/T6] [--json 输出路径]

退出码：全部达标 0，否则 1；CLI 不存在、执行失败或输出格式不对 2；一对都没比到也算失败，不许空集合通过。
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
MIGRATION_DIR = Path(__file__).resolve().parent.parent
TOLERANCE = 0.01
SYNTHETIC_BOLD_TOLERANCE = 0.25
BUILTIN_FAMILIES = ("春风楷", "千图小兔", "FrederickatheGreat", "Neoneon")
WIDTH = "width"
INK = ("left", "right", "ascent", "descent")
FIELDS = (WIDTH, *INK)


def first_family(font: str) -> str:
    rest = font
    for prefix in ("bold ", "italic "):
        if rest.startswith(prefix):
            rest = rest[len(prefix):]
    if "px " in rest:
        rest = rest.split("px ", 1)[1]
    return rest.split(",")[0].strip().strip("\"'")


def synthetic_bold(font: str) -> bool:
    """这个字体串的墨迹可能来自内置字体的合成粗体字形。"""
    return font.startswith("bold ") and first_family(font) in BUILTIN_FAMILIES


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--cli", type=Path, default=REPO / "target" / "release" / "yiyin-cli")
    parser.add_argument("--font-dir", type=Path, default=REPO / "web" / "assets" / "font")
    parser.add_argument("--task-dir", type=Path, default=MIGRATION_DIR / "tasks" / "T6")
    parser.add_argument("--json", type=Path)
    args = parser.parse_args()
    if not args.cli.exists():
        print(f"找不到 {args.cli}，先 cargo build --release --locked", file=sys.stderr)
        return 2
    inputs_path, golden_path = args.task_dir / "measure-inputs.json", args.task_dir / "measure-golden.json"
    for path in (inputs_path, golden_path):
        if not path.exists():
            print(f"找不到 {path}", file=sys.stderr)
            return 2
    pairs = json.loads(inputs_path.read_text(encoding="utf-8"))
    golden = json.loads(golden_path.read_text(encoding="utf-8"))["out"]
    if len(pairs) != len(golden):
        print(f"黄金表与输入条数不一致：{len(golden)} 对 {len(pairs)}", file=sys.stderr)
        return 2

    proc = subprocess.run([str(args.cli), "measure", "--font-dir", str(args.font_dir), "--inputs", str(inputs_path)],
                          capture_output=True, text=True, timeout=600)
    if proc.returncode != 0:
        print(f"yiyin-cli measure 退出码 {proc.returncode}: {proc.stderr.strip()[:300]}", file=sys.stderr)
        return 2
    try:
        rust = json.loads(proc.stdout)["out"]
    except (ValueError, KeyError, TypeError) as error:
        print(f"yiyin-cli measure 的输出不是约定的格式（{{\"out\": [...]}}）: {error}；开头是 {proc.stdout[:200]!r}", file=sys.stderr)
        return 2
    if not isinstance(rust, list) or len(rust) != len(pairs):
        print(f"yiyin-cli measure 输出 {len(rust) if isinstance(rust, list) else type(rust).__name__} 项，输入 {len(pairs)} 项", file=sys.stderr)
        return 2

    rows: list[dict] = []
    for index, (pair, gold, ours) in enumerate(zip(pairs, golden, rust)):
        needs_system = bool(pair.get("system_fallback"))
        emboldened = synthetic_bold(pair["font"])
        ink_tolerance = SYNTHETIC_BOLD_TOLERANCE if emboldened else TOLERANCE
        diffs: list[dict] = []
        unmeasured = not isinstance(ours, dict) or any(ours.get(field) is None for field in FIELDS)
        if unmeasured:
            diffs.append({"path": "*", "golden": "(有值)", "rust": "未量"})
        else:
            # 宽度：不走系统字体的要逐位相同，走的按容差。
            width_diff = abs(ours[WIDTH] - gold[WIDTH])
            width_bad = width_diff > TOLERANCE if needs_system else ours[WIDTH] != gold[WIDTH]
            if width_bad:
                diffs.append({"path": WIDTH, "golden": gold[WIDTH], "rust": ours[WIDTH]})
            for field in INK:
                if abs(ours[field] - gold[field]) > ink_tolerance:
                    diffs.append({"path": field, "golden": gold[field], "rust": ours[field]})
        rows.append({"index": index, "font": pair["font"], "text": pair["text"], "system_fallback": needs_system,
                     "synthetic_bold": emboldened, "unmeasured": unmeasured, "passed": not diffs, "diffs": diffs})

    def gap(row: dict, path: str) -> float:
        return max((abs(d["golden"] - d["rust"]) for d in row["diffs"] if d["path"] == path), default=0.0)

    plain = [row for row in rows if not row["system_fallback"]]
    system = [row for row in rows if row["system_fallback"]]
    emboldened = [row for row in rows if row["synthetic_bold"]]
    exact = sum(1 for row in plain if not any(d["path"] == WIDTH for d in row["diffs"]))
    system_width_gap = max((gap(row, WIDTH) for row in system), default=0.0)
    ink_gaps = {field: max((gap(row, field) for row in rows if not row["synthetic_bold"]), default=0.0) for field in INK}
    emboldened_gaps = {field: max((gap(row, field) for row in emboldened), default=0.0) for field in INK}
    unmeasured = sum(1 for row in rows if row["unmeasured"])
    failed = [row for row in rows if not row["passed"]]

    print(f"宽度逐位相同 {exact}/{len(plain)}（不交给系统字体的对）")
    print(f"交给系统字体的 {len(system)} 对：宽度在 {TOLERANCE} 像素内的 "
          f"{sum(1 for row in system if not any(d['path'] == WIDTH for d in row['diffs']))}/{len(system)}，最大差 {system_width_gap:.3g}")
    print(f"墨迹框最大差（像素，{len(rows) - len(emboldened)} 对按 {TOLERANCE} 验收）："
          + "  ".join(f"{field} {ink_gaps[field]:.3g}" for field in INK))
    print(f"合成粗体字面的墨迹框最大差（像素，{len(emboldened)} 对按 {SYNTHETIC_BOLD_TOLERANCE} 验收）："
          + "  ".join(f"{field} {emboldened_gaps[field]:.3g}" for field in INK))
    print(f"未量的对：{unmeasured}")
    for row in failed[:12]:
        for diff in row["diffs"][:5]:
            print(f"    #{row['index']} {row['font']}  {row['text']!r}  {diff['path']}: 黄金 {diff['golden']!r} | Rust {diff['rust']!r}")
    if len(failed) > 12:
        print(f"    ……另有 {len(failed) - 12} 对不达标")
    if args.json:
        args.json.parent.mkdir(parents=True, exist_ok=True)
        args.json.write_text(json.dumps(rows, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    ok = rows and not failed
    print("RESULT:", "PASS" if ok else "FAIL")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
