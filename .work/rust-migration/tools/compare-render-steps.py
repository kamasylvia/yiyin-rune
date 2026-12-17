#!/usr/bin/env python3
"""逐层比较遗留版与 Rust 版的渲染步骤（T7 对照）。

遗留侧读黄金语料里某个夹具的成品图、``mask.png`` 与 ``geometry.json``；Rust 侧读
``yiyin-cli render-steps`` 写出的 ``composite.png``、``mask.png``、``bg.png``、``steps.json``。
黄金语料里没有单独的背景图与转正后的主图：转正后的主图通过成品里的主图矩形比较；
背景通过遮罩的 RGB 比较，因为遮罩在照片矩形之外是不透明的，阴影与覆盖层都烙在它的 RGB 里，
成品里照片以外的背景全部来自这一层。

用法::

    uv run --with pillow --with numpy python3 compare-render-steps.py \
        <黄金用例目录> <夹具名> <Rust 步骤输出目录> [--encode <Rust 编码成品>] [--json 输出路径]

各层标准（蓝图 §4.3，可用参数覆盖）：

===============  =========================================================
层               标准
===============  =========================================================
main             成品里主图矩形（四周内缩圆角半径）逐像素：平均绝对差 ≤ 1.0，99 分位 ≤ 4
mask_alpha       遮罩 alpha 缩到 1/8：平均绝对差 ≤ 6
mask_rgb         遮罩 RGB 缩到 1/32，照片矩形之外（含阴影带）：各块差的均值 ≤ 6 且 99 分位 ≤ 12；
                可比较区域不足 1% 判错
solid_bg         纯色背景：成品四角 16×16 的块与期望色的平均绝对差 ≤ 1，黄金与 Rust 两侧都要满足
composite        合成结果缩到 1/8：平均绝对差 ≤ 6
brightness       平均亮度差 ≤ 0.5
encode           （可选）Rust 编码成品与黄金成品全分辨率：平均绝对差 ≤ 2
===============  =========================================================

退出码：全部达标 0，否则 1；缺文件返回 2。
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

CORNER_BLOCK = 16
CORNER_INSET = 2


def load_rgba(path: Path) -> np.ndarray:
    with Image.open(path) as img:
        return np.asarray(img.convert("RGBA"))


def block_mean(channel: np.ndarray, factor: int) -> np.ndarray:
    height = (channel.shape[0] // factor) * factor
    width = (channel.shape[1] // factor) * factor
    trimmed = channel[:height, :width].astype(np.float64)
    return trimmed.reshape(height // factor, factor, width // factor, factor).mean(axis=(1, 3))


def mean_abs_diff(a: np.ndarray, b: np.ndarray) -> float:
    return float(np.abs(a.astype(np.float64) - b.astype(np.float64)).mean())


def crop(channel: np.ndarray, left: int, top: int, width: int, height: int) -> np.ndarray:
    height = min(height, channel.shape[0] - top)
    width = min(width, channel.shape[1] - left)
    return channel[max(top, 0): top + height, max(left, 0): left + width]


def compare_main(golden_output: np.ndarray, rust_composite: np.ndarray, main: dict, radius: float) -> dict:
    inset = int(np.ceil(radius)) + 2
    left, top = main["left"] + inset, main["top"] + inset
    width, height = main["w"] - 2 * inset, main["h"] - 2 * inset
    region_golden = crop(golden_output, left, top, width, height)[..., :3]
    region_rust = crop(rust_composite, left, top, width, height)[..., :3]
    if region_golden.shape != region_rust.shape:
        return {"ok": False, "reason": f"主图区域尺寸不一致 {region_golden.shape} vs {region_rust.shape}"}
    diff = np.abs(region_golden.astype(np.int32) - region_rust.astype(np.int32))
    mad = float(diff.mean())
    p99 = float(np.percentile(diff, 99))
    return {"ok": mad <= 1.0 and p99 <= 4.0, "mad": mad, "p99": p99, "region": [left, top, width, height]}


def compare_mask(golden_mask: np.ndarray, rust_mask: np.ndarray, main: dict, blur: float) -> dict:
    """遮罩的 alpha 是二值的：照片矩形内全透明，外部全不透明，阴影与 0.2 的覆盖层都烙在 RGB 里。

    所以 RGB 一层比较的是照片矩形之外的整块（含阴影带），它是模糊背景唯一的比较通道。
    """
    result: dict = {}
    if golden_mask.shape != rust_mask.shape:
        return {"ok": False, "reason": f"遮罩尺寸不一致 {golden_mask.shape[:2]} vs {rust_mask.shape[:2]}"}
    alpha_mad = mean_abs_diff(block_mean(golden_mask[..., 3], 8), block_mean(rust_mask[..., 3], 8))
    result["alpha_mad"] = alpha_mad
    result["alpha_ok"] = alpha_mad <= 6.0

    factor = 32
    golden_small = np.stack([block_mean(golden_mask[..., i], factor) for i in range(3)], axis=-1)
    rust_small = np.stack([block_mean(rust_mask[..., i], factor) for i in range(3)], axis=-1)
    # 只排除压到照片矩形边缘的块（半透明只出现在圆角与锯齿处）；块中心离矩形一个块宽以内的不算。
    expand = factor
    rows = (np.arange(golden_small.shape[0]) + 0.5) * factor
    cols = (np.arange(golden_small.shape[1]) + 0.5) * factor
    excluded = ((rows[:, None] >= main["top"] - expand) & (rows[:, None] < main["top"] + main["h"] + expand)
                & (cols[None, :] >= main["left"] - expand) & (cols[None, :] < main["left"] + main["w"] + expand))
    included = ~excluded
    result["rgb_included_ratio"] = float(included.mean())
    if result["rgb_included_ratio"] < 0.01:
        # 可比较的区域太小就明确判错，不能让空集合蒙混成通过。
        result["rgb_mad"] = None
        result["rgb_ok"] = False
        result["reason"] = "照片矩形之外可比较的区域不足 1%"
    else:
        # 整片取平均会把局部错误稀释掉（300×300 的区域全错也只让均值动 1），
        # 所以同时看每个 32×32 块的差的 99 分位：占面积 1% 以上的局部错误一定落在它上面。
        diff = np.abs(golden_small - rust_small).mean(axis=-1)[included]
        result["rgb_mad"] = float(diff.mean())
        result["rgb_p99"] = float(np.percentile(diff, 99))
        result["rgb_max"] = float(diff.max())
        result["rgb_ok"] = result["rgb_mad"] <= 6.0 and result["rgb_p99"] <= 12.0
    result["ok"] = result["alpha_ok"] and result["rgb_ok"]
    return result


def corner_blocks(image: np.ndarray) -> list[np.ndarray]:
    """四角各取一块：16×16 像素，内缩 2 像素。

    块不能取大：小图的留白只有几十像素，48×48 的块会压到阴影带，与纯色的差能到 2 以上。
    """
    size, inset = CORNER_BLOCK, CORNER_INSET
    height, width = image.shape[:2]
    return [image[y: y + size, x: x + size, :3].astype(np.float64) for (y, x) in (
        (inset, inset), (inset, width - size - inset), (height - size - inset, inset), (height - size - inset, width - size - inset))]


def compare_solid(expected_color: list[float], golden_output: np.ndarray, rust_composite: np.ndarray) -> dict:
    """纯色背景：成品四角与期望色的平均绝对差 ≤ 1，两侧都要满足。

    遗留把纯色背景存成 JPEG 再读回，但均匀色块只有直流系数，往返不改变像素值；
    黄金语料里 #fff 与 #222222 的四角与配置色的差都是 0。
    """
    expected = np.array(expected_color, dtype=np.float64)
    golden_mad = [float(np.abs(block - expected).mean()) for block in corner_blocks(golden_output)]
    rust_mad = [float(np.abs(block - expected).mean()) for block in corner_blocks(rust_composite)]
    worst = max(golden_mad + rust_mad)
    return {"ok": worst <= 1.0, "golden_corner_mad": golden_mad, "rust_corner_mad": rust_mad, "expected_color": list(expected_color)}


def compare_composite(golden_output: np.ndarray, rust_composite: np.ndarray) -> dict:
    if golden_output.shape[:2] != rust_composite.shape[:2]:
        return {"ok": False, "reason": f"合成尺寸不一致 {golden_output.shape[:2]} vs {rust_composite.shape[:2]}"}
    small_golden = np.stack([block_mean(golden_output[..., i], 8) for i in range(3)], axis=-1)
    small_rust = np.stack([block_mean(rust_composite[..., i], 8) for i in range(3)], axis=-1)
    mad = mean_abs_diff(small_golden, small_rust)
    return {"ok": mad <= 6.0, "mad": mad}


def find_output(case_dir: Path, fixture: str) -> Path | None:
    for ext in (".jpg", ".jpeg", ".webp"):
        candidate = case_dir / "output" / f"{fixture}{ext}"
        if candidate.exists():
            return candidate
    return None


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("golden_case", type=Path)
    parser.add_argument("fixture")
    parser.add_argument("rust_dir", type=Path)
    parser.add_argument("--encode", type=Path, help="Rust 侧编码后的成品，用来单独评编码器")
    parser.add_argument("--json", type=Path)
    args = parser.parse_args()

    dump_dir = args.golden_case / "dump" / args.fixture
    output_path = find_output(args.golden_case, args.fixture)
    needed = [dump_dir / "geometry.json", dump_dir / "mask.png", output_path,
              args.rust_dir / "composite.png", args.rust_dir / "mask.png", args.rust_dir / "steps.json"]
    missing = [str(p) for p in needed if p is None or not Path(p).exists()]
    if missing:
        print("缺少文件:", *missing, sep="\n  ", file=sys.stderr)
        return 2

    geometry = json.loads((dump_dir / "geometry.json").read_text(encoding="utf-8"))
    options = json.loads((args.golden_case / "effective-config.json").read_text(encoding="utf-8"))["options"]
    steps = json.loads((args.rust_dir / "steps.json").read_text(encoding="utf-8"))

    golden_output = load_rgba(output_path)
    rust_composite = load_rgba(args.rust_dir / "composite.png")
    golden_mask = load_rgba(dump_dir / "mask.png")
    rust_mask = load_rgba(args.rust_dir / "mask.png")
    main_rect = geometry["main"]
    mask_meta = geometry["mask"] or {}

    results: dict[str, dict] = {}
    results["composite"] = compare_composite(golden_output, rust_composite)
    results["main"] = compare_main(golden_output, rust_composite, main_rect, float(mask_meta.get("cornerRadius") or 0))
    results["mask"] = compare_mask(golden_mask, rust_mask, main_rect, float(mask_meta.get("blur") or 0))

    golden_brightness = mask_meta.get("averageBrightness")
    rust_brightness = steps.get("averageBrightness")
    if golden_brightness is not None and rust_brightness is not None:
        delta = abs(float(golden_brightness) - float(rust_brightness))
        results["brightness"] = {"ok": delta <= 0.5, "delta": delta, "golden": golden_brightness, "rust": rust_brightness}
    else:
        results["brightness"] = {"ok": (golden_brightness is None) == (rust_brightness is None),
                                 "golden": golden_brightness, "rust": rust_brightness}

    if options.get("solid_bg"):
        bg = load_rgba(args.rust_dir / "bg.png")
        expected = bg[bg.shape[0] // 2, bg.shape[1] // 2, :3].astype(np.float64).tolist()
        results["solid_bg"] = compare_solid(expected, golden_output, rust_composite)

    if args.encode and args.encode.exists():
        encoded = load_rgba(args.encode)
        if encoded.shape[:2] == golden_output.shape[:2]:
            results["encode"] = {"ok": mean_abs_diff(encoded[..., :3], golden_output[..., :3]) <= 2.0,
                                 "mad": mean_abs_diff(encoded[..., :3], golden_output[..., :3])}
        else:
            results["encode"] = {"ok": False, "reason": f"尺寸不一致 {encoded.shape[:2]} vs {golden_output.shape[:2]}"}

    passed = True
    for name, item in results.items():
        passed = passed and bool(item.get("ok"))
        detail = {k: (round(v, 4) if isinstance(v, float) else v) for k, v in item.items() if k not in {"ok"}}
        print(f"{name:14s} {'PASS' if item.get('ok') else 'FAIL'} {detail}")

    summary = {"golden_case": str(args.golden_case), "fixture": args.fixture, "rust_dir": str(args.rust_dir),
               "passed": passed, "layers": results}
    if args.json:
        args.json.parent.mkdir(parents=True, exist_ok=True)
        args.json.write_text(json.dumps(summary, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print("RESULT:", "PASS" if passed else "FAIL")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
