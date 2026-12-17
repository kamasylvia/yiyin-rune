#!/usr/bin/env python3
"""生成遗留版黄金语料（T0b）并测量遗留基线。

对每组配置变体写一份任务文件，调用遗留批量 harness（``yarn batch --job``）产出成品图与各层转储，
统一放在 ``.work/rust-migration/golden/<用例编号>/``。小体积的 JSON（几何、Exif、生效配置、计时）
另存一份到 ``golden-meta/`` 并生成带 SHA-256 的清单，供 Rust 版 ``yiyin-cli`` 对照。

用法::

    # 生成全部语料（先跑 default，后面若干用例以它的生效配置为底）
    uv run python3 make-corpus.py --fixtures /abs/fixtures-dir corpus

    # 只跑指定用例
    uv run python3 make-corpus.py --fixtures /abs/fixtures-dir corpus --only rate-3-2,webp

    # 列出用例
    uv run python3 make-corpus.py corpus --list

    # 基准负载：6 张图乘默认配置，预热一次后正式跑三次
    uv run python3 make-corpus.py --fixtures /abs/fixtures-dir bench

依赖 T0c 之后的 harness（``effective-config.json`` 与峰值内存字段）。
"""

from __future__ import annotations

import argparse
import copy
import hashlib
import json
import os
import platform
import shutil
import subprocess
import sys
import time
from pathlib import Path

TOOLS_DIR = Path(__file__).resolve().parent
MIGRATION_DIR = TOOLS_DIR.parent
REPO = MIGRATION_DIR.parents[1]
GOLDEN = MIGRATION_DIR / "golden"
META = MIGRATION_DIR / "golden-meta"
RUN_TIMEOUT_S = 20 * 60

# 全部夹具：默认配置这一组用全部 12 张，覆盖大图与各亮度档位。
ALL_FIXTURES = [
    "nikon_z62_landscape", "sony_a7m4_portrait", "canon_r5_square_dark",
    "fujifilm_xt5_pano_dark2", "dji_fc3582_small_dark3", "apple_iphone15pro_landscape",
    "nikon_z62_orientation6", "sony_a7m4_square", "canon_landscape_normal",
    "fujifilm_x100vi_portrait", "dji_mavic3_pano", "noexif_small_normal",
]
# 常规用例默认用的小图集：两张 1MP、两张 9MP、一张 16MP 全景，含三个亮度档位。
SMALL_FIXTURES = [
    "dji_fc3582_small_dark3", "noexif_small_normal", "canon_r5_square_dark",
    "sony_a7m4_square", "fujifilm_xt5_pano_dark2",
]
PORTRAIT_FIXTURES = ["sony_a7m4_portrait", "fujifilm_x100vi_portrait", "nikon_z62_orientation6"]
# 基准负载：24MP 横图、带方向 6 的竖图、方图、全景、暗图、小图各一张。
BENCH_FIXTURES = [
    "nikon_z62_landscape", "nikon_z62_orientation6", "sony_a7m4_square",
    "fujifilm_xt5_pano_dark2", "canon_r5_square_dark", "dji_fc3582_small_dark3",
]


def opts(**overrides: object) -> dict:
    """一组 options 覆盖项。harness 会把它浅合并到默认值上。"""
    return dict(overrides)


def build_cases(base: dict) -> dict[str, dict]:
    """返回「用例编号 → 任务配置」。``base`` 是 default 用例的生效配置。"""
    small = SMALL_FIXTURES
    cases: list[tuple[str, dict, list[str]]] = [
        ("default", {}, ALL_FIXTURES),
        # 背景
        ("solid-white", {"options": opts(solid_bg=True)}, small),
        ("solid-dark", {"options": opts(solid_bg=True, solid_color="#222222")}, small),
        # 模糊量 0 在遗留版里被当成 100（``bg_blur || 100``）。这个用例固定的是缺陷本身；
        # Rust 版修正后它按有意偏离豁免，见 ``parity-allowlist.json``。
        ("blur-0", {"options": opts(bg_blur=0)}, small),
        ("blur-1", {"options": opts(bg_blur=1)}, small),
        ("blur-50", {"options": opts(bg_blur=50)}, small),
        # 150 超出界面滑块上限（100），用来覆盖大半径。
        ("blur-150", {"options": opts(bg_blur=150)}, small),
        # 宽高比与横屏
        ("rate-3-2", {"options": opts(bg_rate_show=True, bg_rate={"w": 3, "h": 2})}, small),
        ("rate-1-1", {"options": opts(bg_rate_show=True, bg_rate={"w": 1, "h": 1})}, small),
        ("rate-4-5", {"options": opts(bg_rate_show=True, bg_rate={"w": 4, "h": 5})}, small),
        ("landscape-portrait", {"options": opts(landscape=True)}, PORTRAIT_FIXTURES),
        # 圆角与阴影
        ("radius-off", {"options": opts(radius_show=False)}, small),
        ("radius-5", {"options": opts(radius=5)}, small),
        ("radius-25", {"options": opts(radius=25)}, small),
        ("shadow-off", {"options": opts(shadow_show=False)}, small),
        # 阴影 0：内容高度按 ``shadow || 0`` 算，遮罩模糊按 ``shadow || 6`` 算，两处不一致，
        # 阴影没有预留空间，会被画布边缘裁掉。
        ("shadow-0", {"options": opts(shadow=0)}, small),
        ("shadow-20", {"options": opts(shadow=20)}, small),
        # 输出
        ("jpeg-q80", {"options": opts(quality=80)}, small),
        ("webp", {"options": opts(output_format="webp")}, small),
        ("webp-q80", {"options": opts(output_format="webp", quality=80)}, small),
        # 版面
        ("main-rate-70", {"options": opts(main_img_w_rate=70)}, small),
        ("main-rate-50", {"options": opts(main_img_w_rate=50)}, small),
        # 上下留白 5% 会被阴影高度（主图高 × 6%）吞掉，与默认用例等价，用来固定 ``max`` 的边界；
        # 6% 刚好越过边界。
        ("margin-5", {"options": opts(mini_top_bottom_margin=5)}, small),
        ("margin-6", {"options": opts(mini_top_bottom_margin=6)}, small),
        ("margin-15", {"options": opts(mini_top_bottom_margin=15)}, small),
        ("text-margin-2", {"options": opts(text_margin=2)}, small),
        # 默认字体
        ("font-chunfeng", {"options": opts(font="春风楷")}, small),
        ("font-qiantu", {"options": opts(font="千图小兔")}, small),
        ("font-fredericka", {"options": opts(font="FrederickatheGreat")}, small),
        ("font-neoneon", {"options": opts(font="Neoneon")}, small),
    ]

    temps = copy.deepcopy(base["temps"])

    all3 = copy.deepcopy(temps)
    for t in all3:
        if t["key"] == "exif-params-1":
            t["use"] = True
    cases.append(("temps-all3", {"temps": all3}, small))

    def custom_temp(key: str, name: str, text: str, **font: object) -> dict:
        return {
            "key": f"custom-{key}", "name": name, "temp": text, "use": True, "type": "custom",
            "verticalAlign": "baseline",
            "font": {"size": 2.5, "font": "", "bold": False, "italic": False, "color": "", "caseType": "default", **font},
            "position": {"left": None, "right": None, "top": None, "bottom": None},
        }

    cases.append((
        "temp-custom-datetime",
        {"temps": temps + [custom_temp("dt", "日期与档位", "{DateTimeOriginal} {ExposureProgram} {MeteringMode} {WhiteBalance}")]},
        small,
    ))
    cases.append((
        "temp-italic-color",
        {"temps": temps + [custom_temp("lens", "镜头", "{LensModel} {LensMake}", italic=True, color="#ffcc00", size=1.8)]},
        small,
    ))
    cases.append((
        "temp-upcase",
        {"temps": temps + [custom_temp("up", "大写", "{Make} {Model}", caseType="upcase", size=1.5)]},
        small,
    ))

    center = copy.deepcopy(temps)
    by_key_center = {t["key"]: t for t in center}
    by_key_center["make-model"]["verticalAlign"] = "center"
    by_key_center["exif-params"]["verticalAlign"] = "center"
    cases.append(("temp-center", {"temps": center}, small))

    fields = copy.deepcopy(base["tempFields"])

    hidden_model = copy.deepcopy(fields)
    for f in hidden_model:
        if f["key"] == "Model":
            f["show"] = False
    cases.append(("field-model-hidden", {"tempFields": hidden_model}, small))

    # 字段级字体覆盖以 ``font.use`` 为门控（``getFont`` / ``mergeFontParam`` / ``getMaxFontParam``），
    # 不打开 ``use`` 的话改 size、color 都不生效，用例会与默认用例完全相同。
    # 字段只有被模板引用才会出现在输出里，默认模板都不含 ``{PersonalSign}``，所以这里要加一条模板。
    custom_sign = copy.deepcopy(fields)
    for f in custom_sign:
        if f["key"] == "PersonalSign":
            f["use"] = True
            f["forceUse"] = True
            f["value"] = "壹印 · 测试签名"
            f["font"] = {**f["font"], "use": True, "size": 2, "bold": True}
    sign_temps = temps + [custom_temp("sign", "签名", "{PersonalSign}")]
    cases.append(("field-sign-custom", {"tempFields": custom_sign, "temps": sign_temps}, small))

    red_iso = copy.deepcopy(fields)
    for f in red_iso:
        if f["key"] == "ISO":
            f["font"] = {**f["font"], "use": True, "size": 3, "color": "#ff0000"}
    cases.append(("field-iso-red-big", {"tempFields": red_iso}, small))

    cases.append((
        "combo-a",
        {"options": opts(solid_bg=True, radius=10, shadow=10, bg_rate_show=True, bg_rate={"w": 1, "h": 1},
                         mini_top_bottom_margin=8, text_margin=1)},
        small,
    ))
    cases.append((
        "combo-b",
        {"options": opts(bg_blur=30, radius_show=False, shadow_show=False, landscape=True,
                         output_format="webp", quality=90)},
        small,
    ))
    return {cid: {"config": cfg, "inputs": inputs} for cid, cfg, inputs in cases}


def load_fixtures(fixtures_dir: Path) -> dict[str, Path]:
    manifest = json.loads((fixtures_dir / "manifest.json").read_text(encoding="utf-8"))
    return {Path(item["file"]).stem: fixtures_dir / item["file"] for item in manifest["fixtures"]}


def sha256_of(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def write_job(job_path: Path, config: dict, inputs: list[Path], out_dir: Path) -> None:
    job_path.parent.mkdir(parents=True, exist_ok=True)
    payload = {"config": config, "inputs": [str(p) for p in inputs], "outDir": str(out_dir)}
    job_path.write_text(json.dumps(payload, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def run_job(job_path: Path, log_path: Path) -> int:
    log_path.parent.mkdir(parents=True, exist_ok=True)
    with log_path.open("w", encoding="utf-8") as log:
        started = time.time()
        proc = subprocess.run(["yarn", "batch", "--job", str(job_path)], cwd=REPO, stdout=log, stderr=subprocess.STDOUT, timeout=RUN_TIMEOUT_S)
        log.write(f"\n[make-corpus] exit={proc.returncode} wall={time.time() - started:.1f}s\n")
    return proc.returncode


def collect(case_id: str, out_dir: Path, inputs: list[Path], config: dict) -> dict:
    """把小体积 JSON 复制到 golden-meta，并登记成品与转储文件的哈希。"""
    case_meta = META / case_id
    if case_meta.exists():
        shutil.rmtree(case_meta)
    case_meta.mkdir(parents=True)
    files: list[dict] = []
    for path in sorted(out_dir.rglob("*")):
        if not path.is_file():
            continue
        rel = path.relative_to(out_dir)
        if rel.parts[0] in {"userdata", ".cache"}:
            continue
        if path.suffix == ".json":
            target = case_meta / rel
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(path, target)
        files.append({"path": str(rel), "bytes": path.stat().st_size, "sha256": sha256_of(path)})
    timing = {}
    if (out_dir / "timing.json").exists():
        timing = json.loads((out_dir / "timing.json").read_text(encoding="utf-8"))
    return {"inputs": [p.name for p in inputs], "config": config, "timing": timing, "files": files}


def command_corpus(args: argparse.Namespace, fixtures: dict[str, Path]) -> int:
    base_path = GOLDEN / "default" / "effective-config.json"
    if args.list:
        if not base_path.exists():
            print("还没有 default 用例的生效配置，先不带 --only 跑一次 corpus。")
            return 0
        for case_id in build_cases(json.loads(base_path.read_text(encoding="utf-8"))):
            print(case_id)
        return 0
    missing = [name for name in ALL_FIXTURES if name not in fixtures]
    if missing:
        print(f"fixtures 目录缺少这些图片: {missing}", file=sys.stderr)
        return 2

    # 第一步必须先有 default，其余用例以它的生效配置里的字段表与模板表为底。
    if "default" in args.only or not base_path.exists():
        out_dir = GOLDEN / "default"
        job = GOLDEN / "jobs" / "default.json"
        write_job(job, {}, [fixtures[n] for n in ALL_FIXTURES], out_dir)
        code = run_job(job, META / "default.run.log")
        if code != 0:
            print(f"default 用例失败，退出码 {code}，日志 {META / 'default.run.log'}", file=sys.stderr)
            return code
        manifest_path = META / "MANIFEST.json"
        manifest = json.loads(manifest_path.read_text(encoding="utf-8")) if manifest_path.exists() else {}
        record = collect("default", out_dir, [fixtures[n] for n in ALL_FIXTURES], {})
        record["status"] = "ok"
        manifest["default"] = record
        manifest_path.write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        print("[corpus] default 完成", flush=True)

    base = json.loads(base_path.read_text(encoding="utf-8"))
    cases = build_cases(base)
    only = set(args.only)
    manifest_path = META / "MANIFEST.json"
    manifest = json.loads(manifest_path.read_text(encoding="utf-8")) if manifest_path.exists() else {}

    for case_id, case in cases.items():
        if case_id == "default" or (only and case_id not in only):
            continue
        out_dir = GOLDEN / case_id
        inputs = [fixtures[n] for n in case["inputs"]]
        job = GOLDEN / "jobs" / f"{case_id}.json"
        write_job(job, case["config"], inputs, out_dir)
        print(f"[corpus] {case_id} ...", flush=True)
        code = run_job(job, META / f"{case_id}.run.log")
        if code != 0:
            print(f"  失败，退出码 {code}", file=sys.stderr)
            manifest[case_id] = {"status": "failed", "exit": code}
            continue
        record = collect(case_id, out_dir, inputs, case["config"])
        record["status"] = "ok"
        manifest[case_id] = record
        t = record["timing"]
        print(f"  完成：{len(record['files'])} 个文件，total={t.get('total')}ms，peak={t.get('peakWorkingSetKb')}KB", flush=True)

    manifest_path.write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    ok = sum(1 for v in manifest.values() if v.get("status") == "ok")
    print(f"[corpus] 完成：{ok}/{len(manifest)} 个用例有效，清单 {manifest_path}")
    return 0 if all(v.get("status") == "ok" for v in manifest.values()) else 1


def command_bench(args: argparse.Namespace, fixtures: dict[str, Path]) -> int:
    out_dir = GOLDEN / "bench"
    job = GOLDEN / "jobs" / "bench.json"
    inputs = [fixtures[n] for n in BENCH_FIXTURES]
    write_job(job, {}, inputs, out_dir)
    runs: list[dict] = []
    for index in range(args.repeats + 1):
        label = "warmup" if index == 0 else f"run{index}"
        print(f"[bench] {label} ...", flush=True)
        # 记录运行前后的系统负载：四个阶段的对比要在相近负载下才有意义。
        load_before = os.getloadavg()
        code = run_job(job, META / f"bench-{label}.run.log")
        load_after = os.getloadavg()
        if code != 0:
            print(f"  {label} 失败，退出码 {code}", file=sys.stderr)
            return code
        timing = json.loads((out_dir / "timing.json").read_text(encoding="utf-8"))
        runs.append({"label": label, **timing,
                     "loadavg_before": [round(v, 2) for v in load_before],
                     "loadavg_after": [round(v, 2) for v in load_after]})
        print(f"  tasks_sum={sum(timing.get('tasks', []))}ms total={timing.get('total')}ms peak={timing.get('peakWorkingSetKb')}KB "
              f"load1={load_before[0]:.2f}", flush=True)
    summary = {
        "inputs": [p.name for p in inputs], "repeats": args.repeats, "runs": runs,
        "host": {"platform": platform.platform(), "machine": platform.machine(), "ncpu": os.cpu_count(),
                 "cargo": None},
    }
    summary["host"]["cargo"] = shutil.which("cargo")
    (META / "bench.json").write_text(json.dumps(summary, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"[bench] 结果 {META / 'bench.json'}")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=["corpus", "bench"])
    parser.add_argument("--fixtures", type=Path, help="`yarn batch --make-fixtures` 生成的目录")
    parser.add_argument("--only", default="", help="只跑这些用例，逗号分隔")
    parser.add_argument("--repeats", type=int, default=3, help="bench 正式运行次数")
    parser.add_argument("--list", action="store_true", help="只列出用例")
    args = parser.parse_args()
    if args.command == "corpus" and args.list:
        return command_corpus(args, {})
    if args.fixtures is None:
        parser.error("需要 --fixtures")
    args.only = [s.strip() for s in args.only.split(",") if s.strip()]
    fixtures = load_fixtures(args.fixtures)
    META.mkdir(parents=True, exist_ok=True)
    if args.command == "corpus":
        return command_corpus(args, fixtures)
    return command_bench(args, fixtures)


if __name__ == "__main__":
    sys.exit(main())
