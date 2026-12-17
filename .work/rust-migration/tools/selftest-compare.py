#!/usr/bin/env python3
"""对照脚本的自检：用黄金语料与它自己比，再用扰动后的数据比。

五个对照脚本（``compare-case.py``、``compare-text-layers.py``、``compare-render-steps.py``、``compare-geometry.py``、
``compare-exif.py``）是 T4 到 T8 验收的依据，脚本自身有错会把后面的评审带偏。本脚本搭一棵与 Rust 输出同形的目录树：

- 正向：树里的文件全部取自黄金语料（``composite.png`` 由黄金成品转存），三个脚本都必须判通过；
  要跑 ``yiyin-cli`` 的两个脚本用假的 CLI（``selftest-fake-cli.py``）回放黄金转储，也必须判通过；
- 扰动：逐项改一处，对应的层必须判不通过，其余层不受影响。

用法::

    uv run --with pillow --with numpy python3 selftest-compare.py [--work <临时目录>]

退出码：全部符合预期 0，否则 1。
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

TOOLS_DIR = Path(__file__).resolve().parent
MIGRATION_DIR = TOOLS_DIR.parent
GOLDEN = MIGRATION_DIR / "golden"
CASES = ["solid-white", "blur-50", "shadow-0"]


def link_tree(golden_case: Path, rust_case: Path) -> None:
    """把黄金用例目录按 Rust 输出的布局复制一份：普通文件用链接，另补 composite.png。"""
    shutil.rmtree(rust_case, ignore_errors=True)
    (rust_case / "output").mkdir(parents=True)
    for item in (golden_case / "output").iterdir():
        (rust_case / "output" / item.name).symlink_to(item)
    (rust_case / "effective-config.json").symlink_to(golden_case / "effective-config.json")
    for dump in (golden_case / "dump").iterdir():
        target = rust_case / "dump" / dump.name
        target.mkdir(parents=True)
        for item in dump.iterdir():
            if item.suffix == ".json":
                # JSON 复制而不是链接：后面的扰动要改它。
                shutil.copy2(item, target / item.name)
            else:
                (target / item.name).symlink_to(item)
        output = next((golden_case / "output").glob(f"{dump.name}.*"))
        with Image.open(output) as img:
            img.convert("RGB").save(target / "composite.png")
        geometry = json.loads((target / "geometry.json").read_text(encoding="utf-8"))
        # texts.json 按 yiyin-cli render-text 的契约造：顶层是对象，图层在 texts 键下。
        (target / "texts.json").write_text(
            json.dumps({"texts": geometry["texts"]}, ensure_ascii=False), encoding="utf-8")
        (target / "steps.json").write_text(json.dumps({
            "averageBrightness": (geometry.get("mask") or {}).get("averageBrightness"),
        }), encoding="utf-8")
        if json.loads((golden_case / "effective-config.json").read_text(encoding="utf-8"))["options"].get("solid_bg"):
            color = json.loads((golden_case / "effective-config.json").read_text(encoding="utf-8"))["options"]["solid_color"]
            value = color.lstrip("#")
            value = "".join(ch * 2 for ch in value) if len(value) == 3 else value
            rgb = tuple(int(value[i: i + 2], 16) for i in (0, 2, 4))
            Image.new("RGB", (64, 64), rgb).save(target / "bg.png")


def run(script: str, *args: str, env: dict[str, str] | None = None) -> tuple[int, str]:
    proc = subprocess.run([sys.executable, str(TOOLS_DIR / script), *args], capture_output=True, text=True,
                          env={**os.environ, **(env or {})})
    return proc.returncode, proc.stdout + proc.stderr


def case_layers(output: str) -> dict:
    """从 compare-case.py 的输出里取出夹具 / 层 → 是否通过。"""
    layers: dict[tuple[str, str], bool] = {}
    for line in output.splitlines():
        if line.startswith("    ") and " / " in line and ":" in line and not line.startswith("    豁免"):
            head = line.strip().split(":", 1)[0]
            fixture, layer = head.split(" / ")
            layers[(fixture, layer)] = False
    return layers


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--work", type=Path, default=Path("/tmp/yiyin-compare-selftest"))
    args = parser.parse_args()
    root = args.work / "rust"
    expectations: list[tuple[str, bool]] = []
    last: dict[str, str] = {}

    def expect(name: str, ok: bool, output: str = "") -> None:
        expectations.append((name, ok))
        last[name] = output
        print(f"{'ok  ' if ok else 'FAIL'} {name}")
        if not ok and output:
            print("\n".join("      | " + line for line in output.splitlines()[-25:]))

    for case in CASES:
        link_tree(GOLDEN / case, root / case)

    # ---- 正向：黄金与自身比 ----
    report = args.work / "positive.json"
    code, output = run("compare-case.py", "--all", "--rust-root", str(root), "--only", ",".join(CASES), "--json", str(report))
    expect("compare-case 正向退出码为 0", code == 0, output)
    expect("compare-case 正向三个用例全过", output.count(" PASS ") == len(CASES) and "RESULT: PASS" in output, output)
    summaries = json.loads(report.read_text(encoding="utf-8"))
    zero_error = all(s["stats"]["encode_mad_max"] == 0 and s["stats"]["text_iou_min"] == 1 and s["stats"]["text_mad_max"] == 0
                     for s in summaries)
    expect("compare-case 正向误差为零（编码 MAD 0、文字 IoU 1、MAD 0）", zero_error, output)

    fixture = "sony_a7m4_square"
    code, output = run("compare-text-layers.py", str(GOLDEN / CASES[1] / "dump" / fixture), str(root / CASES[1] / "dump" / fixture))
    expect("compare-text-layers 正向 IoU=1、MAD=0", code == 0 and "IoU=1.0000 MAD=0.00" in output, output)

    # ---- compare-text-layers 带已知偏差登记表：仿 T6b 那 8 处偏差的形态造数据 ----
    # Rust 侧第 0 层宽加 1、第 1、2 段的 x 加 1（位置随上一段的宽度平移）、第 0 段的 h 加 1，PNG 右侧补一列透明。
    known_fixture = ""
    for dump_dir in sorted((GOLDEN / CASES[1] / "dump").iterdir()):
        texts = json.loads((dump_dir / "geometry.json").read_text(encoding="utf-8"))["texts"]
        if texts and len(texts[0]["segments"]) >= 3:
            known_fixture = dump_dir.name
            break
    known_golden = GOLDEN / CASES[1] / "dump" / known_fixture
    known_rust = root / CASES[1] / "dump" / known_fixture
    original_texts = (known_rust / "texts.json").read_text(encoding="utf-8")
    texts = json.loads(original_texts)
    texts["texts"][0]["w"] += 1
    texts["texts"][0]["segments"][0]["h"] += 1
    texts["texts"][0]["segments"][1]["x"] += 1
    texts["texts"][0]["segments"][2]["x"] += 1
    (known_rust / "texts.json").write_text(json.dumps(texts, ensure_ascii=False), encoding="utf-8")
    png_link = known_rust / "text_0.png"
    png_target = png_link.resolve()
    png_link.unlink()
    with Image.open(png_target) as img:
        base = img.convert("RGBA")
    padded = Image.new("RGBA", (base.width + 1, base.height), (0, 0, 0, 0))
    padded.paste(base, (0, 0))
    padded.save(png_link)
    registry_dir = args.work / "known-registry"
    registry_dir.mkdir(parents=True, exist_ok=True)

    def registry(name: str, entries: list[dict]) -> Path:
        path = registry_dir / name
        path.write_text(json.dumps({"entries": entries}, ensure_ascii=False), encoding="utf-8")
        return path

    def entry(segment: int | None, field: str) -> dict:
        return {"case": CASES[1], "fixture": known_fixture, "layer": 0, "segment": segment, "field": field, "max_delta": 1.0}

    full = registry("full.json", [entry(None, "w"), entry(0, "h"), entry(1, "x"), entry(2, "x")])
    code, output = run("compare-text-layers.py", str(known_golden), str(known_rust))
    expect("compare-text-layers 宽与两段位置各差 1、不带登记表 → 不通过", code == 1 and "RESULT: FAIL" in output, output)
    code, output = run("compare-text-layers.py", str(known_golden), str(known_rust), "--known", str(full))
    expect("compare-text-layers 带登记表 → 通过，那一层标为不计入判定",
           code == 0 and "RESULT: PASS" in output and "登记的已知偏差，不计入判定" in output, output)
    code, output = run("compare-text-layers.py", str(known_golden), str(known_rust),
                       "--known", str(registry("h-only.json", [entry(0, "h")])))
    expect("compare-text-layers 只登记 h、没登记 w 与 x → 仍不通过", code == 1 and "RESULT: FAIL" in output, output)
    (known_rust / "texts.json").write_text(original_texts, encoding="utf-8")
    png_link.unlink()
    png_link.symlink_to(png_target)
    code, output = run("compare-text-layers.py", str(known_golden), str(known_rust), "--known", str(full))
    expect("compare-text-layers 登记了却不再有差值 → 过期，不通过", code == 1 and "过期" in output and "RESULT: FAIL" in output, output)

    # ---- compare-text-layers 的混合图层与颜色门槛 ----
    # 黄金语料里四个字体用例各有四个夹具的第 0 层同时有图标段与合成粗体文字段。图标容差只量过图标段，套到整层上
    # 会冤枉文字区，所以分区判定：文字区擦掉 5% 的墨迹要能过（整层已低于图标容差），图标区擦掉 3% 要挂，
    # 文字区擦掉 15% 也要挂。
    mixed_case = "font-neoneon"
    if (GOLDEN / mixed_case / "dump").is_dir():
        link_tree(GOLDEN / mixed_case, root / mixed_case)
        mixed_fixture = "dji_fc3582_small_dark3"
        mixed_golden = GOLDEN / mixed_case / "dump" / mixed_fixture
        mixed_rust = root / mixed_case / "dump" / mixed_fixture
        mixed_geometry = json.loads((mixed_golden / "geometry.json").read_text(encoding="utf-8"))

        def is_bold(seg: dict) -> bool:
            return seg.get("type") == "text" and str(seg.get("font", "")).startswith("bold ")

        mixed_index, mixed_layer = next(
            (i, t) for i, t in enumerate(mixed_geometry["texts"])
            if any(s.get("type") != "text" for s in t["segments"]) and any(is_bold(s) for s in t["segments"]))
        mixed_png = mixed_rust / f"text_{mixed_index}.png"
        mixed_target = mixed_png.resolve()
        with Image.open(mixed_target) as img:
            mixed_base = np.asarray(img.convert("RGBA")).copy()
        icon_rect = np.zeros(mixed_base.shape[:2], dtype=bool)
        for seg in mixed_layer["segments"]:
            if seg.get("type") != "text":
                top, left = max(int(np.floor(seg["y"])), 0), max(int(np.floor(seg["x"])), 0)
                icon_rect[top:int(np.ceil(seg["y"] + seg["h"])), left:int(np.ceil(seg["x"] + seg["w"]))] = True
        mixed_ink = mixed_base[..., 3] >= 128

        def run_layers(golden: Path, rust: Path, report: Path) -> tuple[int, str, dict]:
            code, output = run("compare-text-layers.py", str(golden), str(rust), "--json", str(report))
            return code, output, json.loads(report.read_text(encoding="utf-8"))

        def erase(base: np.ndarray, ink: np.ndarray, fraction: float, region: np.ndarray, path: Path) -> None:
            """把区域内每隔 step 个取一个的墨迹像素擦掉，让该区的交并比落到 1 − fraction 附近。"""
            rows, cols = np.nonzero(ink & region)
            step = max(2, round(1 / fraction))
            changed = base.copy()
            changed[rows[::step], cols[::step], 3] = 0
            path.unlink(missing_ok=True)
            Image.fromarray(changed).save(path)

        code, output, report = run_layers(mixed_golden, mixed_rust, args.work / "mixed-positive.json")
        layer = report["layers"][mixed_index]
        expect("compare-text-layers 混合层（图标段 + 合成粗体文字段）标为 mixed，正向通过",
               code == 0 and "[mixed]" in output and layer["kind"] == "mixed" and "RESULT: PASS" in output, output)
        erase(mixed_base, mixed_ink, 0.05, ~icon_rect, mixed_png)
        code, output, report = run_layers(mixed_golden, mixed_rust, args.work / "mixed-text.json")
        layer = report["layers"][mixed_index]
        expect("compare-text-layers 混合层文字区擦掉 5% 墨迹 → 按合成粗体容差通过（整层交并比已低于图标容差）",
               code == 0 and 0.90 <= layer["regions"]["text"]["iou"] < 0.985 and layer["iou"] < 0.985
               and layer["layer_ok"] and "RESULT: PASS" in output, output)
        erase(mixed_base, mixed_ink, 0.03, icon_rect, mixed_png)
        code, output, report = run_layers(mixed_golden, mixed_rust, args.work / "mixed-icon.json")
        layer = report["layers"][mixed_index]
        expect("compare-text-layers 混合层图标区擦掉 3% 墨迹 → 图标区不达标，不通过",
               code == 1 and layer["regions"]["icon"]["iou"] < 0.985 and not layer["layer_ok"] and "RESULT: FAIL" in output,
               output)
        erase(mixed_base, mixed_ink, 0.15, ~icon_rect, mixed_png)
        code, output, report = run_layers(mixed_golden, mixed_rust, args.work / "mixed-text-far.json")
        layer = report["layers"][mixed_index]
        expect("compare-text-layers 混合层文字区擦掉 15% 墨迹 → 文字区不达标，不通过",
               code == 1 and layer["regions"]["text"]["iou"] < 0.90 and not layer["layer_ok"] and "RESULT: FAIL" in output,
               output)

        # 先把第 0 层还原成链接：下面的判定按夹具整体退出码，第 0 层留着扰动会让整份夹具不通过。
        mixed_png.unlink()
        mixed_png.symlink_to(mixed_target)

        # 颜色门槛只在两侧都不透明处卡最大差：不透明处改颜色要挂；只擦掉约 8% 的墨迹（alpha 仍在合成粗体容差内、
        # 预乘 RGB 平均差超过 1）要能过。
        bold_index, bold_layer = next(
            ((i, t) for i, t in enumerate(mixed_geometry["texts"])
             if t["segments"] and all(s.get("type") == "text" for s in t["segments"]) and any(is_bold(s) for s in t["segments"])),
            (None, None))
        if bold_index is not None:
            bold_png = mixed_rust / f"text_{bold_index}.png"
            bold_target = bold_png.resolve()
            with Image.open(bold_target) as img:
                bold_base = np.asarray(img.convert("RGBA")).copy()
            recolored = bold_base.copy()
            solid = recolored[..., 3] == 255
            recolored[solid, :3] = np.clip(recolored[solid, :3].astype(np.int32) - 8, 0, 255)
            bold_png.unlink()
            Image.fromarray(recolored).save(bold_png)
            code, output, _report = run_layers(mixed_golden, mixed_rust, args.work / "bold-color.json")
            expect("compare-text-layers 两侧都不透明处颜色差 8 → 不通过",
                   code == 1 and "opaque max=8" in output and "RESULT: FAIL" in output, output)
            erase(bold_base, bold_base[..., 3] >= 128, 0.08, np.ones(bold_base.shape[:2], dtype=bool), bold_png)
            code, output, report = run_layers(mixed_golden, mixed_rust, args.work / "bold-eroded.json")
            layer = report["layers"][bold_index]
            expect("compare-text-layers 只擦掉约 8% 墨迹（预乘 RGB 平均差超过 1，alpha 仍达合成粗体容差）→ 通过",
                   code == 0 and layer["rgb"]["rgb_mad"] > 1.0 and layer["layer_ok"] and "RESULT: PASS" in output, output)
            bold_png.unlink()
            bold_png.symlink_to(bold_target)

    # ---- compare-case 读同一张登记表：几何层按字段放宽，带位置影响的文字图层不计入像素判定 ----
    # Rust 侧 geometry.json 做同样的四处偏差；text_0.png 抹掉约一成墨迹所在的行，让交并比落在 0.8 与 0.95 之间。
    case_geometry_path = known_rust / "geometry.json"
    original_case_geometry = case_geometry_path.read_text(encoding="utf-8")
    case_geometry = json.loads(original_case_geometry)
    case_geometry["texts"][0]["w"] += 1
    case_geometry["texts"][0]["segments"][0]["h"] += 1
    case_geometry["texts"][0]["segments"][1]["x"] += 1
    case_geometry["texts"][0]["segments"][2]["x"] += 1
    case_geometry_path.write_text(json.dumps(case_geometry, ensure_ascii=False), encoding="utf-8")
    with Image.open(known_golden / "text_0.png") as img:
        base = np.asarray(img.convert("RGBA")).copy()
    ink = base[..., 3] >= 128
    row_counts = ink.sum(axis=1)
    removed, rows = 0, []
    for row in np.argsort(-row_counts):
        if removed >= ink.sum() * 0.10:
            break
        rows.append(int(row))
        removed += int(row_counts[row])
    degraded = base.copy()
    degraded[rows, :, 3] = 0
    png_link.unlink()
    Image.fromarray(degraded).save(png_link)

    def run_case(registry_path: Path) -> tuple[int, str, dict, dict]:
        report = args.work / "known-case.json"
        code, output = run("compare-case.py", "--all", "--rust-root", str(root), "--only", CASES[1],
                           "--known", str(registry_path), "--json", str(report))
        summary = json.loads(report.read_text(encoding="utf-8"))[0]
        item = next(entry for entry in summary["results"] if entry["fixture"] == known_fixture)
        return code, output, summary, item

    code, output, summary, item = run_case(args.work / "no-such-registry.json")
    expect("compare-case 有偏差而不带登记表 → 几何层与文字层都不通过",
           code == 1 and not item["layers"]["geometry"]["ok"] and not item["layers"]["text"]["ok"], output)
    code, output, summary, item = run_case(full)
    expect("compare-case 带登记表 → 通过，偏差列进豁免，那一层的像素不计入判定，全等比例不受影响",
           code == 0 and item["layers"]["geometry"]["ok"] and item["layers"]["geometry"]["ratios_ok"]
           and item["layers"]["text"]["ok"] and item["layers"]["text"]["known_layers"] == [0]
           and {entry["key"] for entry in summary["allowlisted"]}
           >= {"texts[0].w", "texts[0].segments[0].h", "texts[0].segments[1].x", "texts[0].segments[2].x", "text_0.png"}, output)
    case_geometry_path.write_text(original_case_geometry, encoding="utf-8")
    png_link.unlink()
    png_link.symlink_to(png_target)
    code, output, summary, item = run_case(full)
    expect("compare-case 登记了却不再有差值 → 几何层不通过（过期）",
           code == 1 and not item["layers"]["geometry"]["ok"] and "过期" in output, output)

    code, output = run("compare-render-steps.py", str(GOLDEN / CASES[1]), fixture, str(root / CASES[1] / "dump" / fixture))
    expect("compare-render-steps 正向通过", code == 0 and "RESULT: PASS" in output, output)
    far_zone = re.search(r"'rgb_included_ratio': ([0-9.]+)", output)
    expect("compare-render-steps 遮罩 RGB 的比较区域不为空", far_zone is not None and float(far_zone.group(1)) > 0.01
           and "'rgb_mad': 0.0" in output, output)

    code, output = run("compare-render-steps.py", str(GOLDEN / CASES[0]), fixture, str(root / CASES[0] / "dump" / fixture))
    expect("compare-render-steps 纯色背景通过", code == 0 and "solid_bg" in output and "RESULT: PASS" in output, output)

    # ---- compare-geometry 与 compare-exif：假 CLI 回放黄金转储，必须判通过 ----
    # 两个脚本都要跑 yiyin-cli。假 CLI 把 --geometry 指向的转储原样打印，exif 子命令到黄金用例里取 exif.json。
    fake_cli = args.work / "fake-yiyin-cli"
    fake_cli.write_text(f"#!{sys.executable}\n" + (TOOLS_DIR / "selftest-fake-cli.py").read_text(encoding="utf-8"), encoding="utf-8")
    fake_cli.chmod(0o755)
    golden_env = {"FAKE_GOLDEN": str(GOLDEN / "default")}

    instances = sum(1 for _ in (MIGRATION_DIR / "golden-meta").glob("*/dump/*/geometry.json"))
    code, output = run("compare-geometry.py", "--cli", str(fake_cli))
    expect(f"compare-geometry 正向（回放转储）{instances} 个夹具实例全等",
           code == 0 and f"合计：{instances}/{instances}" in output and "RESULT: PASS" in output, output)
    code, output = run("compare-geometry.py", "--cli", str(fake_cli), env={"FAKE_PERTURB": "bg.w"})
    expect("compare-geometry 扰动 bg.w → 不通过", code == 1 and "bg.w" in output and "RESULT: FAIL" in output, output)
    code, output = run("compare-geometry.py", "--cli", str(fake_cli), "--meta", str(args.work / "no-such-meta"))
    expect("compare-geometry 一个夹具都没比到 → 不通过（不许空集合通过）", code == 1 and "RESULT: FAIL" in output, output)

    exif_args = ("--cli", str(fake_cli), "--golden", str(GOLDEN / "default"), "--images", str(MIGRATION_DIR / "fixtures"))
    code, output = run("compare-exif.py", *exif_args, env=golden_env)
    expect("compare-exif 正向（回放 exif.json）12 张零差异", code == 0 and "12/12" in output and "RESULT: PASS" in output, output)
    code, output = run("compare-exif.py", *exif_args, env={**golden_env, "FAKE_PERTURB": "Model"})
    expect("compare-exif 扰动 Model → 不通过", code == 1 and "Model" in output and "RESULT: FAIL" in output, output)

    code, output = run("compare-text-geometry.py", "--cli", str(fake_cli))
    expect(f"compare-text-geometry 正向（回放转储）{instances} 个夹具全等",
           code == 0 and f"合计：{instances}/{instances} 个夹具全等" in output and "RESULT: PASS" in output, output)
    code, output = run("compare-text-geometry.py", "--cli", str(fake_cli), env={"FAKE_PERTURB": "seg.w"})
    expect("compare-text-geometry 扰动段宽 → 不通过", code == 1 and "segments[0].w" in output and "RESULT: FAIL" in output, output)
    code, output = run("compare-text-geometry.py", "--cli", str(fake_cli), env={"FAKE_PERTURB": "seg.font"})
    expect("compare-text-geometry 扰动字体串 → 不通过", code == 1 and "segments[0].font" in output and "RESULT: FAIL" in output, output)

    # ---- 扰动：每次只改一处 ----
    dump = root / CASES[1] / "dump" / fixture
    geometry_path = dump / "geometry.json"
    original_geometry = geometry_path.read_text(encoding="utf-8")

    geometry = json.loads(original_geometry)
    geometry["bg"]["w"] += 1
    geometry_path.write_text(json.dumps(geometry, ensure_ascii=False), encoding="utf-8")
    code, output = run("compare-case.py", str(GOLDEN / CASES[1]), str(root / CASES[1]))
    layers = case_layers(output)
    expect("扰动 bg.w → geometry 不通过", code == 1 and (fixture, "geometry") in layers, output)
    geometry_path.write_text(original_geometry, encoding="utf-8")

    geometry = json.loads(original_geometry)
    geometry["texts"][0]["top"] += 3
    geometry_path.write_text(json.dumps(geometry, ensure_ascii=False), encoding="utf-8")
    code, output = run("compare-case.py", str(GOLDEN / CASES[1]), str(root / CASES[1]))
    layers = case_layers(output)
    expect("扰动文字图层 top → geometry 不通过，text 层不受影响", code == 1 and (fixture, "geometry") in layers
           and (fixture, "text") not in layers, output)
    geometry_path.write_text(original_geometry, encoding="utf-8")

    # 只改 exif.json：geometry.json 里那份没动，所以只有 exif 层该报错。
    exif_path = dump / "exif.json"
    original_exif = exif_path.read_text(encoding="utf-8")
    exif = json.loads(original_exif)
    exif["Model"] = "TAMPERED"
    exif_path.write_text(json.dumps(exif, ensure_ascii=False), encoding="utf-8")
    code, output = run("compare-case.py", str(GOLDEN / CASES[1]), str(root / CASES[1]))
    layers = case_layers(output)
    expect("扰动 exif.json 的 Model → 只有 exif 层不通过", code == 1 and (fixture, "exif") in layers and (fixture, "geometry") not in layers, output)
    # 再把 geometry.json 里那份也改掉：geometry 层也该报错。
    geometry = json.loads(original_geometry)
    geometry["exif"]["Model"] = "TAMPERED"
    geometry_path.write_text(json.dumps(geometry, ensure_ascii=False), encoding="utf-8")
    code, output = run("compare-case.py", str(GOLDEN / CASES[1]), str(root / CASES[1]))
    layers = case_layers(output)
    expect("连 geometry.json 里的 Model 一起改 → exif 与 geometry 都不通过", code == 1 and (fixture, "exif") in layers
           and (fixture, "geometry") in layers, output)
    geometry_path.write_text(original_geometry, encoding="utf-8")
    exif_path.write_text(original_exif, encoding="utf-8")

    # 遮罩 RGB：把链接换成副本，在照片矩形之外提亮一块。
    mask_path = dump / "mask.png"
    mask_path.unlink()
    with Image.open(GOLDEN / CASES[1] / "dump" / fixture / "mask.png") as img:
        mask = np.asarray(img.convert("RGBA")).copy()
    mask[0:300, 0:300, :3] = np.clip(mask[0:300, 0:300, :3].astype(np.int16) + 40, 0, 255).astype(np.uint8)
    Image.fromarray(mask).save(mask_path)
    code, output = run("compare-case.py", str(GOLDEN / CASES[1]), str(root / CASES[1]))
    layers = case_layers(output)
    expect("扰动遮罩 RGB（照片之外）→ mask 层不通过", code == 1 and (fixture, "mask") in layers, output)
    code, output = run("compare-render-steps.py", str(GOLDEN / CASES[1]), fixture, str(dump))
    expect("compare-render-steps 对同一扰动也报 mask_rgb 不通过", code == 1 and "mask" in output and "FAIL" in output, output)
    mask_path.unlink()
    mask_path.symlink_to(GOLDEN / CASES[1] / "dump" / fixture / "mask.png")

    composite_path = dump / "composite.png"
    shutil.copy2(composite_path, args.work / "composite.png.bak")
    with Image.open(composite_path) as img:
        pixels = img.convert("RGB").copy()
    width, height = pixels.size
    grid = pixels.load()
    for y in range(0, height, 7):
        for x in range(0, width, 7):
            grid[x, y] = (255, 0, 0)
    pixels.save(composite_path)
    code, output = run("compare-case.py", str(GOLDEN / CASES[1]), str(root / CASES[1]))
    layers = case_layers(output)
    # 稀疏的点错误只在 main 层（逐像素）上报；composite 层是 1/8 粗粒度，按设计不负责它。
    expect("扰动合成图 → main 不通过，geometry 与 text 不受影响", code == 1 and (fixture, "main") in layers
           and (fixture, "geometry") not in layers and (fixture, "text") not in layers, output)
    shutil.copy2(args.work / "composite.png.bak", composite_path)

    # 用纯色背景的成品顶替模糊背景的成品：背景、合成、编码三层都应判错。
    rust_output = root / CASES[1] / "output" / f"{fixture}.jpg"
    rust_output.unlink()
    rust_output.symlink_to(next((GOLDEN / "default" / "output").glob(f"{fixture}.*")))
    code, output = run("compare-case.py", str(GOLDEN / CASES[1]), str(root / CASES[1]))
    expect("已知盲区：模糊量差一倍（100% 顶替 50%）在整图各层上都看不出来", code == 0 and "RESULT: PASS" in output, output)
    # 把 Rust 侧的合成图换成纯色背景那张：背景与合成两层读的是 composite.png，应判错。
    solid_composite = root / CASES[0] / "dump" / fixture / "composite.png"
    shutil.copy2(composite_path, args.work / "composite-blur.png.bak")
    shutil.copy2(solid_composite, composite_path)
    code, output = run("compare-case.py", str(GOLDEN / CASES[1]), str(root / CASES[1]))
    layers = case_layers(output)
    expect("换成纯色背景的合成图 → bg 与 composite 不通过，geometry 不受影响", code == 1 and (fixture, "bg") in layers
           and (fixture, "composite") in layers and (fixture, "geometry") not in layers, output)
    shutil.copy2(args.work / "composite-blur.png.bak", composite_path)

    # 成品文件只有 encode 与 metadata 两层读。
    rust_output.unlink()
    rust_output.symlink_to(next((GOLDEN / CASES[0] / "output").glob(f"{fixture}.*")))
    code, output = run("compare-case.py", str(GOLDEN / CASES[1]), str(root / CASES[1]))
    layers = case_layers(output)
    expect("换成纯色背景的成品 → encode 不通过，bg 不受影响", code == 1 and (fixture, "encode") in layers
           and (fixture, "bg") not in layers, output)
    rust_output.unlink()
    rust_output.symlink_to(next((GOLDEN / CASES[1] / "output").glob(f"{fixture}.*")))

    # 纯色背景把 Rust 侧角落涂灰：bg 层应判错。
    dump = root / CASES[0] / "dump" / fixture
    composite_path = dump / "composite.png"
    shutil.copy2(composite_path, args.work / "composite-solid.png.bak")
    with Image.open(composite_path) as img:
        pixels = img.convert("RGB").copy()
    draw = ImageDraw.Draw(pixels)
    draw.rectangle((0, 0, 20, 20), fill=(200, 200, 200))
    pixels.save(composite_path)
    code, output = run("compare-case.py", str(GOLDEN / CASES[0]), str(root / CASES[0]))
    layers = case_layers(output)
    expect("纯色背景的角落被涂灰 → bg 不通过", code == 1 and (fixture, "bg") in layers, output)
    shutil.copy2(args.work / "composite-solid.png.bak", composite_path)

    # 豁免表只豁免登记的那一对：MeteringMode 改成别的值仍然要报错。
    noexif = "noexif_small_normal"
    exif_path = root / CASES[0] / "dump" / noexif / "exif.json"
    original = exif_path.read_text(encoding="utf-8")
    exif_path.write_text(json.dumps({"MeteringMode": "中央重点测光"}, ensure_ascii=False), encoding="utf-8")
    code, output = run("compare-case.py", str(GOLDEN / CASES[0]), str(root / CASES[0]))
    expect("豁免对不上的 MeteringMode 仍报错", code == 1 and (noexif, "exif") in case_layers(output), output)
    exif_path.write_text(original, encoding="utf-8")

    failed = [name for name, ok in expectations if not ok]
    print(f"\n自检：{len(expectations) - len(failed)}/{len(expectations)} 项符合预期" + (f"；不符合：{failed}" if failed else ""))
    return 0 if not failed else 1


if __name__ == "__main__":
    sys.exit(main())
