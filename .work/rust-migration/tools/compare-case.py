#!/usr/bin/env python3
"""逐用例比较遗留版与 Rust 版的完整输出（T8 总对照）。

黄金侧读 ``golden/<用例>/``，Rust 侧读 ``<rust-root>/<用例>/``，两边目录布局相同：
``output/``、``dump/<夹具>/``、``effective-config.json``。每个夹具逐层比较，每个用例汇成一行。

用法::

    # 全部用例
    uv run --with pillow --with numpy python3 compare-case.py --all --rust-root <目录> [--only a,b] [--json 路径]

    # 单个用例
    uv run --with pillow --with numpy python3 compare-case.py <黄金用例目录> <Rust 用例目录> [--json 路径]

各层标准（蓝图 §4.3）：

===============  =========================================================
层               标准
===============  =========================================================
geometry         尺寸与位置类整数全等；两位小数与浮点中间值误差 ≤ 0.01
exif             14 个字段的字符串全等（有意偏离走小白名单）
text             图层宽高差 ≤ 1 px 且 ≥ 95% 全等；分段 x、y 误差 ≤ 0.01；
                 图层 alpha 交并比 ≥ 0.95、平均绝对差 ≤ 6
mask             遮罩 alpha 缩到 1/8 平均绝对差 ≤ 6；RGB 缩到 1/32 ≤ 6
main             成品里主图矩形平均绝对差 ≤ 1.0，99 分位 ≤ 4
bg               纯色：四角与配置色的平均绝对差 ≤ 1；模糊：缩到 1/32 ≤ 4
composite        合成结果缩到 1/8 平均绝对差 ≤ 6
encode           编码成品全分辨率平均绝对差 ≤ 2
metadata         成品里保留的 EXIF 标签两边一致，方向为 1
===============  =========================================================

有意偏离登记在 ``.work/rust-migration/parity-allowlist.json``。只有当两边的值恰好等于登记的那一对时才豁免，
豁免项仍会单独列出，不计入达标。

上一层带过来的已知偏差登记在 ``tasks/T6b/known-deviations.json``（T6b 评审通过时登记的 8 处：合成粗体墨迹框的残差让取整
跳一格）。几何层里登记过的字段按 ``max_delta`` 放宽；带位置影响的条目（字段是 ``x`` 或 ``w``）所在的文字图层在像素层不计入
判定，只要求交并比 ≥ 0.80；登记了却不再有差值的条目算过期，几何层判不达标（修好了要回登记表销账）。被登记表放过的条目
列在「豁免」里。用 ``--known`` 换一张表（给一个不存在的路径等于不带）。

退出码：全部达标 0，否则 1；缺文件或缺 exiftool 时返回 2。
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import os
import re
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image

TOOLS_DIR = Path(__file__).resolve().parent
MIGRATION_DIR = TOOLS_DIR.parent
REPO = MIGRATION_DIR.parents[1]
GOLDEN = MIGRATION_DIR / "golden"
META = MIGRATION_DIR / "golden-meta"
ALLOWLIST = MIGRATION_DIR / "parity-allowlist.json"
# T6b 的已知偏差登记表；compare-text-layers.py 的 --known 读的是同一张。
KNOWN_REGISTRY = MIGRATION_DIR / "tasks/T6b/known-deviations.json"
KNOWN_MIN_IOU = 0.80
_known_entries: list[dict] = []

METADATA_TAGS = [
    "Orientation", "Make", "Model", "LensMake", "LensModel", "FocalLength", "FocalLengthIn35mmFormat",
    "FNumber", "ISO", "ExposureTime", "ExposureCompensation", "ExposureProgram", "MeteringMode",
    "WhiteBalance", "DateTimeOriginal", "XResolution", "YResolution", "ResolutionUnit",
    "ExifImageWidth", "ExifImageHeight",
]
MIN_IOU = 0.95
MAX_TEXT_MAD = 6.0
MAX_ENCODE_MAD = 2.0
MIN_EXACT_RATIO = 0.95
FONT_RE = re.compile(r"^(?:(bold) )?(?:(italic) )?(?:(\d+(?:\.\d+)?)px )?(.+)$")


def set_known_registry(path: Path | None) -> int:
    """换一张已知偏差登记表（路径不存在就当空表），返回条目数。"""
    global _known_entries
    _known_entries = ctl.load_known(path) if path is not None and path.exists() else []
    return len(_known_entries)


def load_sibling(name: str):
    spec = importlib.util.spec_from_file_location(name.replace("-", "_"), TOOLS_DIR / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ctl = load_sibling("compare-text-layers")
crs = load_sibling("compare-render-steps")


def load_allowlist() -> dict:
    if ALLOWLIST.exists():
        return json.loads(ALLOWLIST.read_text(encoding="utf-8"))
    return {}


def load_rgba(path: Path) -> np.ndarray:
    with Image.open(path) as img:
        return np.asarray(img.convert("RGBA"))


def mad_fullres(a: np.ndarray, b: np.ndarray, chunk_rows: int = 512) -> float:
    """全分辨率 RGB 平均绝对差，按行分块计算，避免整图转整数类型时占用过多内存。"""
    total = 0.0
    for top in range(0, a.shape[0], chunk_rows):
        left = a[top: top + chunk_rows, :, :3].astype(np.int16)
        right = b[top: top + chunk_rows, :, :3].astype(np.int16)
        total += float(np.abs(left - right).sum())
    return total / (a.shape[0] * a.shape[1] * 3)


def parse_font(text: str) -> dict | None:
    match = FONT_RE.match(str(text).strip())
    if not match:
        return None
    return {
        "bold": bool(match.group(1)),
        "italic": bool(match.group(2)),
        "size": float(match.group(3)) if match.group(3) else None,
        "families": [part.strip() for part in match.group(4).split(",")],
    }


def parse_hex_color(text: str) -> list[float] | None:
    value = str(text).strip().lstrip("#")
    if re.fullmatch(r"[0-9a-fA-F]{3}", value):
        value = "".join(ch * 2 for ch in value)
    if not re.fullmatch(r"[0-9a-fA-F]{6}", value):
        return None
    return [int(value[i: i + 2], 16) for i in (0, 2, 4)]


def exiftool_path() -> Path | None:
    override = os.environ.get("EXIFTOOL")
    if override:
        return Path(override)
    candidate = REPO / "dist-electron" / "exiftool" / "exiftool"
    return candidate if candidate.exists() else None


def read_metadata(exiftool: Path, image: Path) -> dict:
    proc = subprocess.run([str(exiftool), "-j", "-n", str(image)], capture_output=True, text=True, timeout=120)
    if proc.returncode != 0:
        raise RuntimeError(f"exiftool 读取失败: {image} {proc.stderr.strip()}")
    data = json.loads(proc.stdout)
    return data[0] if data else {}


class Issues:
    """收集单个夹具各层的结论。``ok`` 表示该层达标，``note`` 是给人看的补充说明。"""

    def __init__(self) -> None:
        self.layers: dict[str, dict] = {}
        self.allowlisted: list[dict] = []

    def set(self, layer: str, ok: bool, **detail) -> None:
        self.layers[layer] = {"ok": bool(ok), **detail}

    def fail(self, layer: str, reason: str) -> None:
        self.layers[layer] = {"ok": False, "reason": reason}

    def passed(self) -> bool:
        return all(item["ok"] for item in self.layers.values())


def cmp_scalar(issues: list, path: str, golden, rust, tol: float = 0.0) -> None:
    if golden is None or rust is None or isinstance(golden, (str, bool)) or isinstance(rust, (str, bool)):
        if golden != rust:
            issues.append({"path": path, "golden": golden, "rust": rust})
        return
    delta = abs(float(golden) - float(rust))
    if delta > tol:
        issues.append({"path": path, "golden": golden, "rust": rust, "delta": delta})


def compare_exif(golden, rust, allow: dict, stats: dict, allowlisted: list[dict]) -> bool:
    """逐字段比较 14 个字段的字符串。返回是否达标，并累计全等与总数。"""
    if not isinstance(golden, dict) or not isinstance(rust, dict):
        ok = golden == rust
        if not ok:
            stats["mismatch"] += 1
        return ok
    ok = True
    for key in sorted(set(golden) | set(rust)):
        g_value = golden.get(key)
        r_value = rust.get(key)
        stats["total"] += 1
        if g_value == r_value:
            stats["exact"] += 1
            continue
        # 豁免表的一个字段可以是单个对象或对象数组；限定到具体图片的条目不在这里生效。
        entry = (allow.get("exif_fields") or {}).get(key)
        entries = entry if isinstance(entry, list) else ([entry] if entry else [])
        if any(item.get("golden") == g_value and item.get("rust") == r_value and not item.get("fixtures") for item in entries):
            reason = next(item.get("reason", "") for item in entries
                          if item.get("golden") == g_value and item.get("rust") == r_value and not item.get("fixtures"))
            allowlisted.append({"key": key, "golden": g_value, "rust": r_value, "reason": reason})
            continue
        ok = False
        stats["mismatch"] += 1
        stats["diffs"].append({"key": key, "golden": g_value, "rust": r_value})
    return ok


def compare_geometry(golden: dict, rust: dict, allow: dict, stats: dict, allowlisted: list[dict],
                     known: dict | None = None) -> Issues:
    known = known or {}
    issues: list = []
    result = Issues()

    for key in ("width", "height", "orientation", "density", "orientedWidth", "orientedHeight"):
        cmp_scalar(issues, f"input.{key}", golden.get("input", {}).get(key), rust.get("input", {}).get(key))
    for key in ("resetW", "resetH"):
        cmp_scalar(issues, f"reset.{key}", golden.get("reset", {}).get(key), rust.get("reset", {}).get(key))
    for key in ("w", "h"):
        cmp_scalar(issues, f"bg.{key}", golden.get("bg", {}).get(key), rust.get("bg", {}).get(key))
    cmp_scalar(issues, "contentHeight", golden.get("contentHeight"), rust.get("contentHeight"), 0.01)
    for key in ("left", "top", "w", "h"):
        cmp_scalar(issues, f"main.{key}", golden.get("main", {}).get(key), rust.get("main", {}).get(key), 0.01)
    for key in ("width", "height"):
        cmp_scalar(issues, f"composite.{key}", golden.get("composite", {}).get(key), rust.get("composite", {}).get(key))
    for key in ("format", "quality"):
        cmp_scalar(issues, f"composite.{key}", golden.get("composite", {}).get(key), rust.get("composite", {}).get(key))

    g_mask, r_mask = golden.get("mask"), rust.get("mask")
    if g_mask is None or r_mask is None:
        if g_mask != r_mask:
            issues.append({"path": "mask", "golden": g_mask, "rust": r_mask})
    else:
        for key in ("canvasWidth", "canvasHeight"):
            cmp_scalar(issues, f"mask.{key}", g_mask.get(key), r_mask.get(key))
        cmp_scalar(issues, "mask.rate", g_mask.get("rate"), r_mask.get("rate"), 1e-9)
        for key in ("rectX", "rectY", "rectWidth", "rectHeight", "cornerRadius", "blur"):
            cmp_scalar(issues, f"mask.{key}", g_mask.get(key), r_mask.get(key), 0.01)
        cmp_scalar(issues, "mask.overlayColor", g_mask.get("overlayColor"), r_mask.get("overlayColor"))
        cmp_scalar(issues, "mask.averageBrightness", g_mask.get("averageBrightness"), r_mask.get("averageBrightness"), 0.5)

    g_texts, r_texts = golden.get("texts") or [], rust.get("texts") or []
    if len(g_texts) != len(r_texts):
        issues.append({"path": "texts.count", "golden": len(g_texts), "rust": len(r_texts)})
    for index, (g_layer, r_layer) in enumerate(zip(g_texts, r_texts)):
        for key in ("left", "top"):
            cmp_scalar(issues, f"texts[{index}].{key}", g_layer.get(key), r_layer.get(key), 0.01)
        stats["texts_total"] += 1
        layer_known = known.get(index, {})
        # 「全等」的统计把登记在册的偏差也算作全等：它们有登记表管着，不该拉低用例级的全等比例。
        layer_exact = g_layer.get("w") == r_layer.get("w") and g_layer.get("h") == r_layer.get("h")
        layer_known_only = all((None, key) in layer_known for key in ("w", "h") if g_layer.get(key) != r_layer.get(key))
        if layer_exact or layer_known_only:
            stats["texts_exact"] += 1
        else:
            cmp_scalar(issues, f"texts[{index}].w", g_layer.get("w"), r_layer.get("w"), 1.0)
            cmp_scalar(issues, f"texts[{index}].h", g_layer.get("h"), r_layer.get("h"), 1.0)
        g_segs, r_segs = g_layer.get("segments") or [], r_layer.get("segments") or []
        # 已知偏差登记表：登记过的字段按 max_delta 放宽，被放过的列进豁免；登记了却不再有差值的条目算过期。
        stale, used = [], []
        for (seg_index, field), allowed in known.get(index, {}).items():
            if seg_index is None:
                g_value, r_value = g_layer.get(field), r_layer.get(field)
                name = f"texts[{index}].{field}"
            elif seg_index < len(g_segs) and seg_index < len(r_segs):
                g_value, r_value = g_segs[seg_index].get(field), r_segs[seg_index].get(field)
                name = f"texts[{index}].segments[{seg_index}].{field}"
            else:
                continue
            delta = abs(float(g_value) - float(r_value))
            if delta == 0:
                stale.append(name)
            else:
                used.append({"key": name, "golden": g_value, "rust": r_value, "reason": "T6b 已知偏差登记表"})
        if stale:
            issues.append({"path": "known-deviations", "detail": "过期的登记条目（差异已消失，请回登记表销账）", "stale": stale})
        else:
            allowlisted.extend(used)
        segments = ctl.compare_segments(
            g_segs, r_segs, 0.01, 1.0,
            {key: value for key, value in known.get(index, {}).items() if key[0] is not None})
        stats["segments_total"] += segments["count"]
        segment_known = {key: value for key, value in known.get(index, {}).items() if key[0] is not None}
        stats["segments_exact"] += sum(
            1 for row in segments["rows"]
            if row["exact"] or all((row["index"], field) in segment_known for field in ("x", "y", "w", "h") if row[f"d_{field}"] != 0))
        if not segments["within_tolerance"] or segments["count_mismatch"]:
            issues.append({"path": f"texts[{index}].segments", "detail": segments["worst_xy"], "worst_wh": segments["worst_wh"]})
        for seg_index, (g_seg, r_seg) in enumerate(zip(g_segs, r_segs)):
            path = f"texts[{index}].segments[{seg_index}]"
            for key in ("type", "value", "color"):
                cmp_scalar(issues, f"{path}.{key}", g_seg.get(key), r_seg.get(key))
            if g_seg.get("src") is not None:
                cmp_scalar(issues, f"{path}.src", Path(str(g_seg.get("src"))).name, Path(str(r_seg.get("src", ""))).name)
            g_font, r_font = parse_font(g_seg.get("font", "")), parse_font(r_seg.get("font", ""))
            if g_font is None or r_font is None or g_font["bold"] != r_font["bold"] or g_font["italic"] != r_font["italic"] \
                    or g_font["families"] != r_font["families"]:
                issues.append({"path": f"{path}.font", "golden": g_seg.get("font"), "rust": r_seg.get("font")})
            elif (g_font["size"] is None) != (r_font["size"] is None) or (
                    g_font["size"] is not None and abs(g_font["size"] - r_font["size"]) > 0.01):
                issues.append({"path": f"{path}.font.size", "golden": g_font["size"], "rust": r_font["size"]})

    exif_stats = {"total": 0, "exact": 0, "mismatch": 0, "diffs": []}
    exif_ok = compare_exif(golden.get("exif"), rust.get("exif"), allow, exif_stats, allowlisted)
    if not exif_ok:
        issues.append({"path": "exif", "detail": exif_stats["diffs"]})

    result.set("geometry", not issues, count=len(issues), issues=issues[:20])
    return result


def compare_bg(golden_output: np.ndarray, rust_composite: np.ndarray, geometry: dict, options: dict) -> dict:
    """纯色背景比四角与配置色；模糊背景比主图与文字以外的区域缩到 1/32 后的差。

    模糊背景的比较区域含阴影带：常见布局里主图四周的留白比阴影的延伸范围还窄，
    排除阴影带之后往往什么都不剩。阴影本身的形状由遮罩的 alpha 一层单独评。
    """
    if options.get("solid_bg"):
        expected = parse_hex_color(options.get("solid_color", "#fff"))
        if expected is None:
            return {"ok": False, "reason": f"无法解析的背景色 {options.get('solid_color')}"}
        return crs.compare_solid(expected, golden_output, rust_composite)

    factor = 32
    height = (golden_output.shape[0] // factor) * factor
    width = (golden_output.shape[1] // factor) * factor
    small = []
    for image in (golden_output, rust_composite):
        small.append(np.stack([crs.block_mean(image[..., channel], factor) for channel in range(3)], axis=-1))
    rows = (np.arange(height // factor) + 0.5) * factor
    cols = (np.arange(width // factor) + 0.5) * factor
    included = np.ones((height // factor, width // factor), dtype=bool)
    main = geometry["main"]

    def exclude(left: float, top: float, w: float, h: float, margin: float) -> None:
        nonlocal included
        included &= ~(((rows[:, None] >= top - margin) & (rows[:, None] < top + h + margin))
                      & ((cols[None, :] >= left - margin) & (cols[None, :] < left + w + margin)))

    exclude(main["left"], main["top"], main["w"], main["h"], factor)
    for layer in geometry.get("texts") or []:
        exclude(layer["left"], layer["top"], layer["w"], layer["h"], 2 * factor)
    ratio = float(included.mean())
    if ratio < 0.01:
        return {"ok": False, "reason": "主图与文字之外可比较的背景区域不足 1%"}
    diff = np.abs(small[0] - small[1]).mean(axis=-1)[included]
    mad = float(diff.mean())
    # 均值之外再看 99 分位，防止局部错误被大片正确像素稀释。
    p99 = float(np.percentile(diff, 99))
    return {"ok": mad <= 4.0 and p99 <= 12.0, "mad": mad, "p99": p99, "included_ratio": ratio}


def compare_metadata(exiftool: Path | None, golden_output: Path, rust_output: Path, allow: dict, allowlisted: list[dict]) -> dict:
    if exiftool is None:
        return {"ok": False, "reason": "找不到 exiftool，可用环境变量 EXIFTOOL 指定"}
    golden_meta = read_metadata(exiftool, golden_output)
    rust_meta = read_metadata(exiftool, rust_output)
    diffs = []
    for tag in METADATA_TAGS:
        g_value, r_value = golden_meta.get(tag), rust_meta.get(tag)
        if g_value == r_value:
            continue
        entry = (allow.get("metadata") or {}).get(tag)
        if entry and entry.get("golden") == g_value and entry.get("rust") == r_value:
            allowlisted.append({"key": tag, "golden": g_value, "rust": r_value, "reason": entry.get("reason", "")})
            continue
        diffs.append({"tag": tag, "golden": g_value, "rust": r_value})
    orientation_ok = str(rust_meta.get("Orientation", "1")) == "1"
    return {"ok": not diffs and orientation_ok, "diffs": diffs, "orientation_ok": orientation_ok}


def find_output(case_dir: Path, fixture: str) -> Path | None:
    for ext in (".jpg", ".jpeg", ".webp"):
        candidate = case_dir / "output" / f"{fixture}{ext}"
        if candidate.exists():
            return candidate
    return None


def compare_fixture(golden_case: Path, rust_case: Path, fixture: str, options: dict, allow: dict,
                    exiftool: Path | None, stats: dict, known: dict | None = None) -> dict:
    g_dump = golden_case / "dump" / fixture
    r_dump = rust_case / "dump" / fixture
    result = Issues()
    known = known or {}

    g_geometry = json.loads((g_dump / "geometry.json").read_text(encoding="utf-8"))
    missing = [str(path) for path in (r_dump / "geometry.json", r_dump / "exif.json", r_dump / "composite.png")
               if not path.exists()]
    g_output = find_output(golden_case, fixture)
    r_output = find_output(rust_case, fixture)
    if g_output is None:
        missing.append(str(g_dump / "../output"))
    if r_output is None:
        missing.append(f"{rust_case / 'output' / fixture}.<ext>")
    text_count = len(g_geometry.get("texts") or [])
    for index in range(text_count):
        if not (r_dump / f"text_{index}.png").exists():
            missing.append(str(r_dump / f"text_{index}.png"))
    if (g_dump / "mask.png").exists() and not (r_dump / "mask.png").exists():
        missing.append(str(r_dump / "mask.png"))
    if missing:
        result.fail("files", "缺少文件: " + ", ".join(missing))
        return {"fixture": fixture, "passed": False, "layers": result.layers, "allowlisted": []}

    if g_output.suffix != r_output.suffix:
        result.fail("files", f"输出格式不一致 {g_output.suffix} vs {r_output.suffix}")
        return {"fixture": fixture, "passed": False, "layers": result.layers, "allowlisted": []}

    r_geometry = json.loads((r_dump / "geometry.json").read_text(encoding="utf-8"))
    # 登记表放过的条目直接进本夹具的豁免清单（几何层自己那份 Issues 不带清单）。
    geometry = compare_geometry(g_geometry, r_geometry, allow, stats, result.allowlisted, known)
    result.layers.update(geometry.layers)

    exif_stats = {"total": 0, "exact": 0, "mismatch": 0, "diffs": []}
    g_exif = json.loads((g_dump / "exif.json").read_text(encoding="utf-8"))
    r_exif = json.loads((r_dump / "exif.json").read_text(encoding="utf-8"))
    exif_ok = compare_exif(g_exif, r_exif, allow, exif_stats, result.allowlisted)
    stats["exif_total"] += exif_stats["total"]
    stats["exif_exact"] += exif_stats["exact"]
    result.set("exif", exif_ok, total=exif_stats["total"], diffs=exif_stats["diffs"][:10])

    # 带位置影响的登记条目（x、w）会让这一层的像素必然偏离黄金：不计入像素判定，只要没崩（交并比的下限）。
    exempt = {index for index, entries in known.items() if ctl.positional(entries)}
    iou_values, mad_values, known_iou_values = [], [], []
    for index in range(text_count):
        alpha = ctl.compare_alpha(ctl.load_alpha(g_dump / f"text_{index}.png"), ctl.load_alpha(r_dump / f"text_{index}.png"))
        if index in exempt:
            known_iou_values.append(alpha["iou"])
            result.allowlisted.append({
                "key": f"text_{index}.png", "golden": "像素层达标", "rust": f"交并比 {alpha['iou']:.4f}",
                "reason": f"T6b 已知偏差登记表：带位置影响的条目，这一层不计入像素判定，只要求交并比 ≥ {KNOWN_MIN_IOU}",
            })
        else:
            iou_values.append(alpha["iou"])
            mad_values.append(alpha["mad"])
    stats["text_iou_min"] = min([stats["text_iou_min"]] + iou_values)
    stats["text_known_iou_min"] = min([stats.get("text_known_iou_min", 1.0)] + known_iou_values)
    stats["text_mad_max"] = max([stats["text_mad_max"]] + mad_values)
    result.set("text", all(v >= MIN_IOU for v in iou_values) and all(v <= MAX_TEXT_MAD for v in mad_values)
               and all(v >= KNOWN_MIN_IOU for v in known_iou_values),
               layers=text_count, iou_min=min(iou_values) if iou_values else 1.0,
               mad_max=max(mad_values) if mad_values else 0.0, known_layers=sorted(exempt))

    golden_output = load_rgba(g_output)
    rust_composite = load_rgba(r_dump / "composite.png")
    main_rect = g_geometry["main"]
    mask_meta = g_geometry.get("mask") or {}
    radius = float(mask_meta.get("cornerRadius") or 0)
    blur = float(mask_meta.get("blur") or 0)

    result.layers["composite"] = crs.compare_composite(golden_output, rust_composite)
    result.layers["main"] = crs.compare_main(golden_output, rust_composite, main_rect, radius)
    if (g_dump / "mask.png").exists():
        result.layers["mask"] = crs.compare_mask(load_rgba(g_dump / "mask.png"), load_rgba(r_dump / "mask.png"), main_rect, blur)
    result.layers["bg"] = compare_bg(golden_output, rust_composite, g_geometry, options)

    rust_output = load_rgba(r_output)
    if rust_output.shape[:2] == golden_output.shape[:2]:
        encode_mad = mad_fullres(golden_output, rust_output)
        result.set("encode", encode_mad <= MAX_ENCODE_MAD, mad=encode_mad)
        stats["encode_mad_max"] = max(stats["encode_mad_max"], encode_mad)
    else:
        result.fail("encode", f"成品尺寸不一致 {golden_output.shape[:2]} vs {rust_output.shape[:2]}")

    result.layers["metadata"] = compare_metadata(exiftool, g_output, r_output, allow, result.allowlisted)
    return {"fixture": fixture, "passed": result.passed(), "layers": result.layers, "allowlisted": result.allowlisted}


def compare_case(case_id: str, golden_case: Path, rust_case: Path, allow: dict, exiftool: Path | None) -> dict:
    options = json.loads((golden_case / "effective-config.json").read_text(encoding="utf-8")).get("options", {})
    stats = {"texts_total": 0, "texts_exact": 0, "segments_total": 0, "segments_exact": 0, "exif_total": 0,
             "exif_exact": 0, "text_iou_min": 1.0, "text_mad_max": 0.0, "encode_mad_max": 0.0}
    fixtures = sorted(path.name for path in (golden_case / "dump").iterdir() if path.is_dir())
    results = [compare_fixture(golden_case, rust_case, fixture, options, allow, exiftool, stats,
                               ctl.known_for(_known_entries, case_id, fixture)) for fixture in fixtures]

    # 整个用例的有意偏离：只豁免登记里点名的层，其余层照常必须达标。被豁免的层单独列出。
    deviation = (allow.get("cases") or {}).get(case_id)
    if deviation:
        for item in results:
            for layer in deviation.get("layers", []):
                info = item["layers"].get(layer)
                if info is not None and not info.get("ok"):
                    item.setdefault("deviated_layers", []).append({
                        "layer": layer, "reason": deviation.get("reason", ""),
                        "detail": {key: value for key, value in info.items() if key != "ok"},
                    })
                    item["layers"][layer] = {"ok": True, "allowlisted": True}

    text_ratio = (stats["texts_exact"] / stats["texts_total"]) if stats["texts_total"] else 1.0
    segment_ratio = (stats["segments_exact"] / stats["segments_total"]) if stats["segments_total"] else 1.0
    ratios_ok = text_ratio >= MIN_EXACT_RATIO and segment_ratio >= MIN_EXACT_RATIO
    for item in results:
        geometry = item["layers"].get("geometry")
        if geometry is not None:
            geometry["texts_exact_ratio"] = text_ratio
            geometry["segments_exact_ratio"] = segment_ratio
            geometry["ratios_ok"] = ratios_ok
            geometry["ok"] = geometry["ok"] and ratios_ok
        item["passed"] = all(layer.get("ok") for layer in item["layers"].values())

    layer_names = ["geometry", "exif", "text", "mask", "main", "bg", "composite", "encode", "metadata"]
    layer_pass = {name: sum(1 for item in results if item["layers"].get(name, {}).get("ok")) for name in layer_names}
    files_failed = sum(1 for item in results if item["layers"].get("files", {}).get("ok") is False)
    return {
        "case": case_id, "fixtures": len(results), "passed": all(item["passed"] for item in results),
        "layer_pass": layer_pass, "files_failed": files_failed, "results": results,
        "allowlisted": [entry for item in results for entry in item["allowlisted"]],
        "deviated": [dict(entry, fixture=item["fixture"]) for item in results for entry in item.get("deviated_layers", [])],
        "stats": {key: (round(value, 4) if isinstance(value, float) else value) for key, value in stats.items()},
    }


def print_case(summary: dict) -> None:
    count = summary["fixtures"]
    parts = [f"{name}={passed}/{count}" for name, passed in summary["layer_pass"].items()]
    if summary["files_failed"]:
        parts.append(f"缺文件={summary['files_failed']}")
    print(f"{summary['case']:22s} {'PASS' if summary['passed'] else 'FAIL'} 夹具 {count} | " + " ".join(parts))
    for item in summary["results"]:
        for name, layer in item["layers"].items():
            if not layer.get("ok"):
                detail = {key: value for key, value in layer.items() if key not in {"ok", "issues"}}
                print(f"    {item['fixture']} / {name}: {json.dumps(detail, ensure_ascii=False, default=str)[:300]}")
                for issue in (layer.get("issues") or [])[:6]:
                    if issue.get("path") == "known-deviations":
                        print(f"        过期的登记条目（差异已消失，请回登记表销账）: {' '.join(issue['stale'])}")
                    else:
                        print(f"        {issue.get('path')}")
    for entry in summary["allowlisted"]:
        print(f"    豁免 {entry['key']}: 遗留 {entry['golden']!r} → Rust {entry['rust']!r}（{entry['reason']}）")
    for entry in summary.get("deviated", []):
        detail = json.dumps(entry["detail"], ensure_ascii=False, default=str)[:200]
        print(f"    有意偏离 {entry['fixture']} / {entry['layer']}: {detail}（{entry['reason']}）")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("golden_case", nargs="?", type=Path)
    parser.add_argument("rust_case", nargs="?", type=Path)
    parser.add_argument("--all", action="store_true", help="按 golden-meta/MANIFEST.json 跑全部用例")
    parser.add_argument("--rust-root", type=Path, help="Rust 输出根目录，其下每个用例一个子目录")
    parser.add_argument("--only", default="", help="只跑这些用例，逗号分隔")
    parser.add_argument("--json", type=Path, help="把完整结果写到这个文件")
    parser.add_argument("--known", type=Path, default=KNOWN_REGISTRY,
                        help="已知偏差登记表（缺省是 T6b 的 tasks/T6b/known-deviations.json；给一个不存在的路径等于不带）")
    args = parser.parse_args()

    allow = load_allowlist()
    set_known_registry(args.known)
    exiftool = exiftool_path()
    summaries: list[dict] = []

    if args.all:
        if args.rust_root is None:
            parser.error("--all 需要 --rust-root")
        manifest = json.loads((META / "MANIFEST.json").read_text(encoding="utf-8"))
        only = {part.strip() for part in args.only.split(",") if part.strip()}
        for case_id, record in manifest.items():
            if record.get("status") != "ok" or (only and case_id not in only):
                continue
            summaries.append(compare_case(case_id, GOLDEN / case_id, args.rust_root / case_id, allow, exiftool))
    else:
        if args.golden_case is None or args.rust_case is None:
            parser.error("需要给出黄金用例目录与 Rust 用例目录，或用 --all --rust-root")
        summaries.append(compare_case(args.golden_case.name, args.golden_case, args.rust_case, allow, exiftool))

    for summary in summaries:
        print_case(summary)
    fixtures = sum(summary["fixtures"] for summary in summaries)
    failed_cases = [summary["case"] for summary in summaries if not summary["passed"]]
    allowlisted = sum(len(summary["allowlisted"]) for summary in summaries)
    print(f"合计：{len(summaries) - len(failed_cases)}/{len(summaries)} 个用例达标，{fixtures} 个夹具，豁免 {allowlisted} 项"
          + (f"；未达标：{', '.join(failed_cases)}" if failed_cases else ""))

    if args.json:
        args.json.parent.mkdir(parents=True, exist_ok=True)
        args.json.write_text(json.dumps(summaries, ensure_ascii=False, indent=2, default=str) + "\n", encoding="utf-8")
    print("RESULT:", "PASS" if not failed_cases else "FAIL")
    return 0 if not failed_cases else 1


if __name__ == "__main__":
    sys.exit(main())
