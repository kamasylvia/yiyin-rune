#!/usr/bin/env python3
"""用黄金语料自己校准对照容差。

把一个用例的成品当成「Rust 版输出」，去和另一个用例的黄金成品比。两个用例只差一项配置，
所以各层指标上的差就是「这项配置取值不同」造成的真实差异。容差必须明显小于它，
否则 Rust 版把配置做错了也查不出来；容差也不必小于遗留版自身的复现误差（它是确定性的，为 0）。

用法::

    uv run --with pillow --with numpy python3 calibrate-tolerances.py [--fixtures a,b] [--json 路径]

默认夹具：sony_a7m4_square（3000×3000，方图）与 dji_fc3582_small_dark3（1200×900，小图）。
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import sys
from pathlib import Path

TOOLS_DIR = Path(__file__).resolve().parent
MIGRATION_DIR = TOOLS_DIR.parent
GOLDEN = MIGRATION_DIR / "golden"

PAIRS = [
    ("blur-1", "default"), ("blur-50", "default"), ("blur-150", "default"),
    ("radius-5", "default"), ("radius-25", "default"), ("radius-off", "default"),
    ("shadow-off", "default"), ("shadow-20", "default"),
    ("margin-6", "default"), ("main-rate-70", "default"),
    ("jpeg-q80", "default"), ("webp-q80", "default"),
    ("font-chunfeng", "default"),
]


def load(name: str):
    spec = importlib.util.spec_from_file_location(name.replace("-", "_"), TOOLS_DIR / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--fixtures", default="sony_a7m4_square,dji_fc3582_small_dark3")
    parser.add_argument("--json", type=Path)
    args = parser.parse_args()
    cc, crs, ctl = load("compare-case"), load("compare-render-steps"), load("compare-text-layers")

    rows = []
    for fixture in [part.strip() for part in args.fixtures.split(",") if part.strip()]:
        base_dir = GOLDEN / "default" / "dump" / fixture
        geometry = json.loads((base_dir / "geometry.json").read_text(encoding="utf-8"))
        base_output = cc.load_rgba(next((GOLDEN / "default" / "output").glob(f"{fixture}.*")))
        base_mask = cc.load_rgba(base_dir / "mask.png")
        options = json.loads((GOLDEN / "default" / "effective-config.json").read_text(encoding="utf-8"))["options"]
        main_rect, mask_meta = geometry["main"], geometry["mask"] or {}
        radius, blur = float(mask_meta.get("cornerRadius") or 0), float(mask_meta.get("blur") or 0)

        for case, _ in PAIRS:
            dump = GOLDEN / case / "dump" / fixture
            if not dump.exists():
                continue
            output_path = next((GOLDEN / case / "output").glob(f"{fixture}.*"), None)
            other_geometry = json.loads((dump / "geometry.json").read_text(encoding="utf-8"))
            row = {"fixture": fixture, "case": case}
            if output_path is None:
                row["note"] = "无成品"
                rows.append(row)
                continue
            output = cc.load_rgba(output_path)
            if output.shape[:2] == base_output.shape[:2]:
                row["encode_fullres"] = round(cc.mad_fullres(base_output, output), 3)
                row["composite_1_8"] = round(crs.compare_composite(base_output, output)["mad"], 3)
                main_cmp = crs.compare_main(base_output, output, main_rect, radius)
                row["main_mad"], row["main_p99"] = round(main_cmp.get("mad", -1), 3), round(main_cmp.get("p99", -1), 2)
                row["bg"] = {key: (round(value, 3) if isinstance(value, float) else value)
                             for key, value in cc.compare_bg(base_output, output, geometry, options).items() if key != "ok"}
            else:
                row["note"] = f"尺寸不同 {output.shape[:2]} vs {base_output.shape[:2]}"
            if (dump / "mask.png").exists():
                mask = crs.compare_mask(base_mask, cc.load_rgba(dump / "mask.png"), main_rect, blur)
                row["mask"] = {key: (round(value, 3) if isinstance(value, float) else value)
                               for key, value in mask.items() if key in ("alpha_mad", "rgb_mad", "rgb_p99", "rgb_max")}
            layers = min(len(geometry["texts"]), len(other_geometry["texts"]))
            ious, mads = [], []
            for index in range(layers):
                alpha = ctl.compare_alpha(ctl.load_alpha(base_dir / f"text_{index}.png"), ctl.load_alpha(dump / f"text_{index}.png"))
                ious.append(round(alpha["iou"], 3))
                mads.append(round(alpha["mad"], 2))
            row["text_iou"], row["text_mad"] = ious, mads
            rows.append(row)

    for row in rows:
        line = f"{row['fixture']:26s} {row['case']:14s}"
        if "note" in row:
            line += " " + row["note"]
        else:
            bg = row["bg"]
            if "mad" in bg:
                bg_text = f"mad={bg['mad']} p99={bg.get('p99')}"
            else:
                corners = bg.get("golden_corner_mad") or bg.get("rust_corner_mad") or []
                bg_text = f"corner={max(corners) if corners else None}"
            mask_text = (f"a={row['mask']['alpha_mad']} rgb={row['mask']['rgb_mad']} p99={row['mask']['rgb_p99']}"
                         if "mask" in row else "-")
            line += (f" encode={row['encode_fullres']:7.3f} comp8={row['composite_1_8']:6.3f} main={row['main_mad']:6.3f}"
                     f" bg[{bg_text}] mask[{mask_text}] text[iou={row['text_iou']} mad={row['text_mad']}]")
        print(line)

    if args.json:
        args.json.parent.mkdir(parents=True, exist_ok=True)
        args.json.write_text(json.dumps(rows, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
