#!/usr/bin/env python3
"""比较遗留版与 Rust 版的文字图层（T6c 对照）。

遗留侧读黄金语料里的 ``geometry.json`` 与 ``text_N.png``；Rust 侧读 ``yiyin-cli render-text`` 写出的
``texts.json`` 与 ``text_N.png``。两侧的图层按序号一一对应。

图层按黄金几何分四类，各用一套 alpha 容差（阈值 128 取掩码后的交并比、全图层素的平均绝对差）：

- ``text``：全是文本段且没有合成粗体（合成粗体 = 字体串以 ``bold `` 开头而首个族不是 PingFang SC）；
- ``icon``：含图标段（``img``），且没有合成粗体文本段；
- ``bold``：全是文本段，含合成粗体；
- ``mixed``：既有图标段又有合成粗体文本段。图标容差是只量图标段得出的，套不到同层的合成粗体文字上，
  所以这一类分区判定：图标段占的矩形（行列按段几何向外取整）按 ``icon`` 的容差，其余像素按 ``bold`` 的容差，
  两个区的平均差各以本区的像素数为分母，两区都达标这一层才达标。

容差来自评审人参考流程的实测成绩（T6c 任务书「通过标准」），可用参数覆盖。另有三条硬要求：图层的
``w``、``h``（``texts.json`` 对 ``geometry.json``）精确相等；两侧 PNG 尺寸相同且宽度等于 ``w``（每个夹具最后一层的
``h`` 是排版后的高度，带着底部间距，PNG 是画布本身，所以高度不拿 ``h`` 比）；颜色通道在预乘之后比，
**两侧都不透明**（alpha 都是 255）的像素上最大差不超过 ``--max-rgb-opaque``。预乘 RGB 的平均差只报告、不卡
（给了 ``--max-rgb-mad`` 才卡）：一侧半透明的像素多半在笔画边缘，那里的颜色差其实来自覆盖率差，已经由 alpha 的
交并比与平均差判过了，再卡一道等于用更紧的门槛重复判同一件事。

退出码：全部达标 0，否则 1。任一侧缺文件时列出缺失并返回 2。

``--known <登记表>``（可选）读 T6b 的已知偏差登记表（``tasks/T6b/known-deviations.json``；条目含 case、fixture、layer、
segment（整层填 null）、field、max_delta）。登记过的位置按 ``max_delta`` 放宽；带位置影响的条目（字段是 ``x`` 或 ``w``，会让
像素偏离黄金）所在的图层不计入通过判定，只要求整层交并比不低于 ``--min-iou-known``，单独汇总；登记了却不再有差值的条目算
「过期」，判失败（修好了要回登记表销账）。用例名与夹具名取自黄金目录的路径（``golden/<用例>/dump/<夹具>``）。

用法::

    uv run --with pillow --with numpy python3 compare-text-layers.py <黄金夹具转储目录> <Rust 输出目录> [--json 输出路径] [--known 登记表]
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

import numpy as np
from PIL import Image

ALPHA_THRESHOLD = 128
DEFAULT_TOLERANCES = {
    "text": (0.995, 0.2),   # 参考流程：交并比 ≥ 0.9990，平均差 ≤ 0.051
    "icon": (0.985, 2.0),   # 参考流程：图标段交并比 ≥ 0.9902，平均差 ≤ 1.31（按非零面积归一）
    "bold": (0.90, 8.0),    # 参考流程（Skia 自己的解析抗锯齿）：交并比 0.925–0.987，平均差 ≤ 7.6
}
FONT_SIZE = re.compile(r"^\d+(?:\.\d+)?px ")
FIELDS = ("x", "y", "w", "h")
EPSILON = 1e-9


def load_rgba(path: Path) -> np.ndarray:
    with Image.open(path) as img:
        return np.asarray(img.convert("RGBA")).astype(np.int32)


def load_alpha(path: Path) -> np.ndarray:
    """只取 alpha 通道。整管线对照（``compare-case.py``）与容差校准按这个接口比较文字图层。"""
    return load_rgba(path)[..., 3]


def synthetic_bold(font: str) -> bool:
    """字体串是 ``[bold ][italic ][<字号>px ][<族>, …]``；粗体而首个族不是 PingFang SC 时浏览器合成粗体。"""
    rest = font[5:] if font.startswith("bold ") else ""
    if not rest:
        return False
    if rest.startswith("italic "):
        rest = rest[7:]
    rest = FONT_SIZE.sub("", rest, count=1)
    first_family = rest.split(",", 1)[0].strip()
    return first_family != "PingFang SC"


def classify(segments: list[dict]) -> str:
    has_icon = any(seg.get("type") != "text" for seg in segments)
    has_bold = any(seg.get("type") == "text" and synthetic_bold(str(seg.get("font", ""))) for seg in segments)
    if has_icon and has_bold:
        return "mixed"
    if has_icon:
        return "icon"
    return "bold" if has_bold else "text"


def load_known(path: Path) -> list[dict]:
    """读已知偏差登记表并校验条目：field 是四个几何字段之一，max_delta 是数。"""
    entries = json.loads(path.read_text(encoding="utf-8"))["entries"]
    for entry in entries:
        if entry.get("field") not in FIELDS or not isinstance(entry.get("max_delta"), (int, float)):
            raise ValueError(f"登记表里有不合法的条目：{entry}")
    return entries


def known_for(entries: list[dict], case: str, fixture: str) -> dict[int, dict[tuple[int | None, str], float]]:
    """取出本夹具的条目并按图层归并：``{图层: {(段下标，字段): 允许的差}}``，段下标为 ``None`` 表示整层。"""
    known: dict[int, dict[tuple[int | None, str], float]] = {}
    for entry in entries:
        if entry["case"] != case or entry["fixture"] != fixture:
            continue
        key = (None if entry["segment"] is None else int(entry["segment"]), entry["field"])
        known.setdefault(int(entry["layer"]), {})[key] = float(entry["max_delta"])
    return known


def positional(known: dict[tuple[int | None, str], float]) -> bool:
    """这些条目里有没有带位置影响的（``x`` 或 ``w``）：有的话这一层的像素必然偏离黄金。"""
    return any(field in ("x", "w") for _, field in known)


def judge(delta: float, base: float, allowed: float | None) -> str:
    """一个字段的判定：``ok``（在基本容差内）、``known``（超出基本容差但在登记的范围内）、``stale``（登记了却没有差值）、
    ``bad``（超出允许的范围）。"""
    if allowed is not None and delta == 0:
        return "stale"
    if delta <= base:
        return "ok"
    if allowed is not None and delta <= allowed + EPSILON:
        return "known"
    return "bad"


def pad(a: np.ndarray, b: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    height = max(a.shape[0], b.shape[0])
    width = max(a.shape[1], b.shape[1])
    pa = np.zeros((height, width) + a.shape[2:], dtype=a.dtype)
    pb = np.zeros((height, width) + b.shape[2:], dtype=b.dtype)
    pa[: a.shape[0], : a.shape[1]] = a
    pb[: b.shape[0], : b.shape[1]] = b
    return pa, pb


def compare_alpha(golden: np.ndarray, rust: np.ndarray) -> dict:
    g, r = pad(golden, rust)
    mask_g, mask_r = g >= ALPHA_THRESHOLD, r >= ALPHA_THRESHOLD
    union = int(np.logical_or(mask_g, mask_r).sum())
    inter = int(np.logical_and(mask_g, mask_r).sum())
    nonzero = int(np.logical_or(g > 0, r > 0).sum())
    diff = np.abs(g - r)
    return {
        "iou": (inter / union) if union else 1.0,
        "mad": float(diff.mean()),
        "mad_nonzero": float(diff.sum()) / nonzero if nonzero else 0.0,
        "golden_size": [int(golden.shape[1]), int(golden.shape[0])],
        "rust_size": [int(rust.shape[1]), int(rust.shape[0])],
    }


def compare_rgb(golden: np.ndarray, rust: np.ndarray) -> dict:
    """颜色通道按预乘比（乘 alpha 后相减），避免反预乘在小 alpha 处的放大。

    最大差只在两侧都不透明的像素上取：一侧半透明的像素多半在笔画边缘，它的颜色差来自覆盖率差，已由 alpha 的判定覆盖。
    """
    g, r = pad(golden, rust)
    ga, ra = g[..., 3], r[..., 3]
    covered = (ga > 0) | (ra > 0)
    pm_g = g[..., :3] * ga[..., None] // 255
    pm_r = r[..., :3] * ra[..., None] // 255
    diff = np.abs(pm_g - pm_r)
    opaque = (ga == 255) & (ra == 255)
    return {
        "rgb_mad": float(diff[covered].mean()) if covered.any() else 0.0,
        "rgb_opaque_max": int(diff[opaque].max()) if opaque.any() else 0,
        "rgb_opaque_pixels": int(opaque.sum()),
    }


def icon_region(segments: list[dict], shape: tuple[int, ...]) -> np.ndarray:
    """图标段占的矩形区域（行列按段的几何向外取整），用来把混合图层分成图标区与文字区。"""
    mask = np.zeros(shape, dtype=bool)
    for seg in segments:
        if seg.get("type") == "text":
            continue
        left = max(int(np.floor(float(seg["x"]))), 0)
        top = max(int(np.floor(float(seg["y"]))), 0)
        right = int(np.ceil(float(seg["x"]) + float(seg["w"])))
        bottom = int(np.ceil(float(seg["y"]) + float(seg["h"])))
        mask[top:bottom, left:right] = True
    return mask


def compare_alpha_in(golden: np.ndarray, rust: np.ndarray, region: np.ndarray) -> dict:
    """在一个区域内算交并比与平均差，平均差的分母是区域内的像素数（与整层的算法同口径）。"""
    g, r = golden[region], rust[region]
    mask_g, mask_r = g >= ALPHA_THRESHOLD, r >= ALPHA_THRESHOLD
    union = int(np.logical_or(mask_g, mask_r).sum())
    inter = int(np.logical_and(mask_g, mask_r).sum())
    return {
        "iou": (inter / union) if union else 1.0,
        "mad": float(np.abs(g - r).mean()) if g.size else 0.0,
        "pixels": int(g.size),
    }


def compare_segments(golden: list[dict], rust: list[dict], tol_xy: float, tol_wh: float,
                     known: dict[tuple[int, str], float] | None = None) -> dict:
    """逐段比 x、y、w、h。``known`` 是本层登记过的 ``(段下标，字段) → 允许的差``。"""
    known = known or {}
    exact = 0
    rows = []
    worst_xy = 0.0
    worst_wh = 0.0
    used: list[str] = []
    stale: list[str] = []
    verdicts_all: list[str] = []
    for index, (g, r) in enumerate(zip(golden, rust)):
        deltas = {field: abs(float(g[field]) - float(r[field])) for field in FIELDS}
        is_exact = all(d == 0 for d in deltas.values())
        exact += int(is_exact)
        worst_xy = max(worst_xy, deltas["x"], deltas["y"])
        worst_wh = max(worst_wh, deltas["w"], deltas["h"])
        verdicts = {field: judge(deltas[field], tol_xy if field in ("x", "y") else tol_wh, known.get((index, field)))
                    for field in FIELDS}
        verdicts_all += list(verdicts.values())
        used += [f"segments[{index}].{field}" for field, verdict in verdicts.items() if verdict == "known"]
        stale += [f"segments[{index}].{field}" for field, verdict in verdicts.items() if verdict == "stale"]
        rows.append({
            "index": index, "type": g.get("type"), "value": g.get("value", "")[:24],
            "d_x": deltas["x"], "d_y": deltas["y"], "d_w": deltas["w"], "d_h": deltas["h"], "exact": is_exact,
            "golden": [g["x"], g["y"], g["w"], g["h"]], "rust": [r["x"], r["y"], r["w"], r["h"]],
        })
    count = max(len(golden), len(rust))
    return {
        "count": count, "count_mismatch": len(golden) != len(rust),
        "exact": exact, "exact_ratio": (exact / count) if count else 1.0,
        "worst_xy": worst_xy, "worst_wh": worst_wh,
        "within_tolerance": len(golden) == len(rust) and "bad" not in verdicts_all,
        "rows": rows, "known": used, "stale": stale,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("golden_dir", type=Path, help="黄金语料的单个夹具转储目录（含 geometry.json 与 text_N.png）")
    parser.add_argument("rust_dir", type=Path, help="yiyin-cli render-text 的 --out 目录")
    parser.add_argument("--json", type=Path, help="把完整结果写到这个文件")
    parser.add_argument("--tol-xy", type=float, default=0.0, help="段的 x、y 容差（T6b 要求精确，缺省 0）")
    parser.add_argument("--tol-wh", type=float, default=0.0, help="段与图层的 w、h 容差（T6c 要求精确，缺省 0）")
    for kind in DEFAULT_TOLERANCES:
        parser.add_argument(f"--min-iou-{kind}", type=float, default=DEFAULT_TOLERANCES[kind][0])
        parser.add_argument(f"--max-mad-{kind}", type=float, default=DEFAULT_TOLERANCES[kind][1])
    parser.add_argument("--min-iou", type=float, help="同 --min-iou-text（兼容旧用法）")
    parser.add_argument("--max-mad", type=float, help="同 --max-mad-text（兼容旧用法）")
    parser.add_argument("--max-rgb-mad", type=float, default=None,
                        help="预乘 RGB 平均差的上限。缺省只报告不卡（这个差主要来自 alpha 的差）；给了数值才卡")
    parser.add_argument("--max-rgb-opaque", type=int, default=4,
                        help="两侧都不透明的像素上预乘 RGB 的最大差上限")
    parser.add_argument("--no-rgb", action="store_true", help="只比 alpha（Rust 侧没有颜色通道时用）")
    parser.add_argument("--min-exact-ratio", type=float, default=1.0, help="图层尺寸全等比例的下限")
    parser.add_argument("--known", type=Path, help="已知偏差登记表（tasks/T6b/known-deviations.json）")
    parser.add_argument("--min-iou-known", type=float, default=0.80,
                        help="登记了带位置影响条目的图层不计入判定，只要求整层交并比不低于这个值")
    args = parser.parse_args()
    tolerances = {kind: [getattr(args, f"min_iou_{kind}"), getattr(args, f"max_mad_{kind}")] for kind in DEFAULT_TOLERANCES}
    if args.min_iou is not None:
        tolerances["text"][0] = args.min_iou
    if args.max_mad is not None:
        tolerances["text"][1] = args.max_mad

    geometry_path = args.golden_dir / "geometry.json"
    texts_path = args.rust_dir / "texts.json"
    missing = [str(p) for p in (geometry_path, texts_path) if not p.exists()]
    if missing:
        print("缺少文件:", *missing, sep="\n  ", file=sys.stderr)
        return 2

    # 用例名与夹具名取自黄金目录的路径：golden/<用例>/dump/<夹具>。
    registry = known_for(load_known(args.known), args.golden_dir.parent.parent.name, args.golden_dir.name) if args.known else {}

    golden_layers = json.loads(geometry_path.read_text(encoding="utf-8"))["texts"]
    # texts.json 与 yiyin-cli text-geometry 的输出同形：顶层是对象，图层在 texts 键下。
    rust = json.loads(texts_path.read_text(encoding="utf-8"))
    if not isinstance(rust, dict) or not isinstance(rust.get("texts"), list):
        print(f'{texts_path} 的顶层应是 {{"texts": […]}}', file=sys.stderr)
        return 2
    rust_layers = rust["texts"]
    for index in range(len(golden_layers)):
        for path in (args.golden_dir / f"text_{index}.png", args.rust_dir / f"text_{index}.png"):
            if not path.exists():
                missing.append(str(path))
    if missing:
        print("缺少文件:", *missing, sep="\n  ", file=sys.stderr)
        return 2

    passed = len(golden_layers) == len(rust_layers)
    layers_exact = 0
    graded = 0
    results = []
    totals: dict[str, dict] = {}
    for index, (g, r) in enumerate(zip(golden_layers, rust_layers)):
        kind = classify(g["segments"])
        known = registry.get(index, {})
        # 带位置影响的条目会让这一层的像素必然偏离黄金：不计入判定，只要没崩（整层交并比的下限）。
        exempt = positional(known)
        golden = load_rgba(args.golden_dir / f"text_{index}.png")
        rust = load_rgba(args.rust_dir / f"text_{index}.png")
        alpha = compare_alpha(golden[..., 3], rust[..., 3])
        rgb = ({"rgb_mad": 0.0, "rgb_opaque_max": 0, "rgb_opaque_pixels": 0} if args.no_rgb
               else compare_rgb(golden, rust))
        segments = compare_segments(g["segments"], r["segments"], args.tol_xy, args.tol_wh,
                                    {key: value for key, value in known.items() if key[0] is not None})
        layer_deltas = {"w": abs(float(g["w"]) - float(r["w"])), "h": abs(float(g["h"]) - float(r["h"]))}
        layer_verdicts = {field: judge(layer_deltas[field], args.tol_wh, known.get((None, field))) for field in ("w", "h")}
        layer_exact = layer_deltas["w"] == 0 and layer_deltas["h"] == 0
        graded += int(not exempt)
        layers_exact += int(layer_exact and not exempt)
        # 转储里最后一层的 h 是排版后的高度（带着底部间距），不是画布高；PNG 的高度只能靠两侧互相比。
        size_ok = "bad" not in layer_verdicts.values() and alpha["rust_size"] == alpha["golden_size"] \
            and alpha["golden_size"][0] == int(g["w"])
        regions = None
        if kind == "mixed":
            # 图标段只按图标自己的保真度要求，其余像素按合成粗体的：两个区分开算、分开判。整层的数字只留作参考。
            padded_g, padded_r = pad(golden[..., 3], rust[..., 3])
            icon = icon_region(g["segments"], padded_g.shape)
            regions = {"icon": compare_alpha_in(padded_g, padded_r, icon),
                       "text": compare_alpha_in(padded_g, padded_r, ~icon)}
            alpha_ok = all(regions[name]["iou"] >= tolerances[tol][0] and regions[name]["mad"] <= tolerances[tol][1]
                           for name, tol in (("icon", "icon"), ("text", "bold")))
        else:
            alpha_ok = alpha["iou"] >= tolerances[kind][0] and alpha["mad"] <= tolerances[kind][1]
        rgb_ok = rgb["rgb_opaque_max"] <= args.max_rgb_opaque \
            and (args.max_rgb_mad is None or rgb["rgb_mad"] <= args.max_rgb_mad)
        # 登记了却不再有差值的条目算过期：修好了必须回登记表销账，否则这里一直判失败。
        stale = [f"layer.{field}" for field, verdict in layer_verdicts.items() if verdict == "stale"] + segments["stale"]
        used = [f"layer.{field}" for field, verdict in layer_verdicts.items() if verdict == "known"] + segments["known"]
        if stale:
            print(f"过期的登记条目（差异已消失，请回登记表销账）：layer {index} {' '.join(stale)}")
        if exempt:
            layer_ok = alpha["iou"] >= args.min_iou_known and not stale
        else:
            layer_ok = size_ok and segments["within_tolerance"] and alpha_ok and rgb_ok and not stale
        passed = passed and layer_ok
        results.append({
            "layer": index, "kind": kind, "layer_ok": layer_ok, "size_ok": size_ok, "alpha_ok": alpha_ok, "rgb_ok": rgb_ok,
            "layer_exact": layer_exact, "golden_wh": [g["w"], g["h"]], "rust_wh": [r["w"], r["h"]],
            "iou": alpha["iou"], "mad": alpha["mad"], "mad_nonzero": alpha["mad_nonzero"], "rgb": rgb, "segments": segments,
            "regions": regions,
            "exempt": exempt, "known_used": used, "stale": stale,
        })
        total = totals.setdefault("known" if exempt else kind,
                                  {"count": 0, "exact": 0, "iou_min": 1.0, "mad_max": 0.0, "mad_nonzero_max": 0.0})
        total["count"] += 1
        total["exact"] += int(alpha["mad"] == 0)
        total["iou_min"] = min(total["iou_min"], alpha["iou"])
        total["mad_max"] = max(total["mad_max"], alpha["mad"])
        total["mad_nonzero_max"] = max(total["mad_nonzero_max"], alpha["mad_nonzero"])
        if regions is not None:
            for name, values in regions.items():
                total[f"iou_min_{name}"] = min(total.get(f"iou_min_{name}", 1.0), values["iou"])
                total[f"mad_max_{name}"] = max(total.get(f"mad_max_{name}", 0.0), values["mad"])
        mark = "（登记的已知偏差，不计入判定）" if exempt else ""
        verdict = ("KNOWN" if exempt else "PASS") if layer_ok else "FAIL"
        detail = ""
        if regions is not None:
            detail = (f" | 图标区 IoU={regions['icon']['iou']:.4f} MAD={regions['icon']['mad']:.3f}"
                      f" 文字区 IoU={regions['text']['iou']:.4f} MAD={regions['text']['mad']:.3f}")
        print(
            f"layer {index} [{kind}]{mark}: size {g['w']}x{g['h']} vs {r['w']}x{r['h']} | "
            f"IoU={alpha['iou']:.4f} MAD={alpha['mad']:.2f} (nonzero {alpha['mad_nonzero']:.3f}){detail} | "
            f"rgb pm MAD={rgb['rgb_mad']:.3f} opaque max={rgb['rgb_opaque_max']} | "
            f"segments exact={segments['exact']}/{segments['count']} worstXY={segments['worst_xy']:.4f} worstWH={segments['worst_wh']:.4f} | "
            f"{verdict}"
        )

    layer_count = max(len(golden_layers), len(rust_layers))
    exact_ratio = (layers_exact / graded) if graded else 1.0
    if len(golden_layers) != len(rust_layers):
        print(f"图层数不一致: 黄金 {len(golden_layers)}，Rust {len(rust_layers)}")
    if exact_ratio < args.min_exact_ratio:
        print(f"图层尺寸全等比例 {exact_ratio:.3f} 低于 {args.min_exact_ratio}（不计入判定的 {layer_count - graded} 层不参与统计）")
        passed = False
    for kind, total in sorted(totals.items()):
        if kind == "known":
            print(f"known: {total['count']} 层（登记的已知偏差，不计入判定），交并比最低 {total['iou_min']:.4f}，"
                  f"要求 ≥ {args.min_iou_known}")
            continue
        if kind == "mixed":
            print(f"mixed: {total['count']} 层（图标段与合成粗体文字段都有，分区判定），逐像素全同 {total['exact']}，"
                  f"图标区交并比最低 {total['iou_min_icon']:.4f}、平均差最大 {total['mad_max_icon']:.3f}"
                  f"（要求 交并比 ≥ {tolerances['icon'][0]}、平均差 ≤ {tolerances['icon'][1]}）；"
                  f"文字区交并比最低 {total['iou_min_text']:.4f}、平均差最大 {total['mad_max_text']:.3f}"
                  f"（要求 交并比 ≥ {tolerances['bold'][0]}、平均差 ≤ {tolerances['bold'][1]}）")
            continue
        print(f"{kind}: {total['count']} 层，逐像素全同 {total['exact']}，交并比最低 {total['iou_min']:.4f}，"
              f"平均差最大 {total['mad_max']:.3f}（按非零面积归一 {total['mad_nonzero_max']:.3f}），"
              f"要求 交并比 ≥ {tolerances[kind][0]}、平均差 ≤ {tolerances[kind][1]}")

    summary = {
        "golden_dir": str(args.golden_dir), "rust_dir": str(args.rust_dir), "passed": passed,
        "layer_count": layer_count, "layer_exact_ratio": exact_ratio,
        "known_registry": str(args.known) if args.known else None,
        "totals": totals, "tolerances": tolerances, "layers": results,
    }
    if args.json:
        args.json.parent.mkdir(parents=True, exist_ok=True)
        args.json.write_text(json.dumps(summary, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print("RESULT:", "PASS" if passed else "FAIL")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
