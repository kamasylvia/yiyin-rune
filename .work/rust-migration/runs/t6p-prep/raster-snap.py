#!/usr/bin/env python3
"""纵向对齐的可行性实验：给不做 hinting 的字形轮廓加一个简化的纵向 hint，看能把纯 Rust 路线拉到离黄金多近。

做法（只画常规文字，五个 PingFang 用例；合成粗体另议）：

1. 用 skia-python 取无 hinting 的字形路径（等价于 Rust 里 ttf-parser / skrifa 给的轮廓），横向落点量化到 1/4 像素；
2. 纵向对齐：横线段（两端 y 几乎相同的直线段）的两个端点，y 取整到最近的像素边界；连接两个被对齐端点的线段或曲线，
   控制点按两端位移线性插值跟着走；没有横线段的轮廓不动；
3. 画出来后分别按「线性覆盖率」与「CoreGraphics 的线性化加亮度」换算成 alpha，对黄金打分。

用法（仓库根目录）::

    uv run --with uharfbuzz --with fonttools --with numpy --with skia-python --with pillow python3 \\
        .work/rust-migration/runs/t6p-prep/raster-snap.py [--mode none,snap] [--flat 0.05]
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import math
import sys
from pathlib import Path

import numpy as np
import skia
from PIL import Image

MIGRATION = Path(__file__).resolve().parents[2]
GOLDEN = MIGRATION / "golden"
GOLDEN_META = MIGRATION / "golden-meta"
CASES = ["default", "temp-italic-color", "temp-center", "field-sign-custom", "field-iso-red-big"]


def load(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def quarter(x: float) -> float:
    """横向落点量化到 1/4 像素（Skia 字形定位的精度）。"""
    return math.floor(x * 4.0 + 0.5) / 4.0


def path_points(path: skia.Path) -> list[tuple[int, list[tuple[float, float]]]]:
    """把 skia 路径读成 (动词, 点列表)：0 移动 1 直线 2 二次 3 圆锥 4 三次 5 闭合。圆锥曲线的权重在最后一起给出。"""
    count_v, count_p = path.countVerbs(), path.countPoints()
    verbs = path.getVerbs(count_v)
    points = path.getPoints(count_p)
    out, index = [], 0
    for verb in verbs:
        need = {0: 1, 1: 1, 2: 2, 3: 2, 4: 3, 5: 0}[int(verb)]
        chunk = [(p.x(), p.y()) for p in points[index:index + need]]
        index += need
        out.append((int(verb), chunk))
    return out


def flatten(path: skia.Path, steps: int = 8) -> list[list[tuple[float, float]]]:
    """把路径拆成轮廓，曲线按固定步数打成线段。8 段够「不做处理」的实验看趋势；要给点做位移时用 32 段以上，
    否则折线本身的误差（交并比约 0.03）会盖住位移的效果。"""
    contours: list[list[tuple[float, float]]] = []
    current: list[tuple[float, float]] = []
    last = (0.0, 0.0)
    for verb, points in path_points(path):
        if verb == 0:
            if len(current) > 1:
                contours.append(current)
            current = [points[0]]
            last = points[0]
        elif verb == 1:
            last = points[-1]
            current.append(last)
        elif verb in (2, 3, 4):
            ctrl = points[:-1]
            end = points[-1]
            for step in range(1, steps + 1):
                t = step / float(steps)
                if verb == 2:
                    x = (1 - t) ** 2 * last[0] + 2 * (1 - t) * t * ctrl[0][0] + t * t * end[0]
                    y = (1 - t) ** 2 * last[1] + 2 * (1 - t) * t * ctrl[0][1] + t * t * end[1]
                else:
                    c1, c2 = ctrl[0], ctrl[-1]
                    x = (1 - t) ** 3 * last[0] + 3 * (1 - t) ** 2 * t * c1[0] + 3 * (1 - t) * t * t * c2[0] + t ** 3 * end[0]
                    y = (1 - t) ** 3 * last[1] + 3 * (1 - t) ** 2 * t * c1[1] + 3 * (1 - t) * t * t * c2[1] + t ** 3 * end[1]
                current.append((x, y))
            last = end
        elif verb == 5:
            if len(current) > 1:
                contours.append(current)
            current = []
    if len(current) > 1:
        contours.append(current)
    return contours


def snap_contour(points: list[tuple[float, float]], flat: float) -> list[tuple[float, float]]:
    """横线段的端点 y 取整到像素边界，其余点在相邻两个被对齐端点之间按弧长比例插值位移。"""
    n = len(points)
    if n < 3:
        return points
    shifts = [0.0] * n
    snapped = [False] * n
    for i in range(n):
        x0, y0 = points[i]
        x1, y1 = points[(i + 1) % n]
        dx = abs(x1 - x0)
        if dx >= 0.6 and abs(y1 - y0) <= flat * max(1.0, dx):
            target = math.floor(y0 + 0.5)
            shifts[i] = target - y0
            snapped[i] = True
    if not any(snapped):
        return points
    # 轮廓闭合：从一个被对齐的点开始走一圈，遇到下一个被对齐点之前按弧长比例插值。
    first = next(i for i in range(n) if snapped[i])
    order = [(first + k) % n for k in range(n + 1)]
    arc = 0.0
    prev_idx, prev_shift, run = order[0], shifts[order[0]], 0.0
    dist = [0.0] * n
    for k in range(1, n + 1):
        idx = order[k]
        x0, y0 = points[prev_idx]
        x1, y1 = points[idx]
        run += math.hypot(x1 - x0, y1 - y0)
        if snapped[idx] or k == n:
            shift_end = shifts[idx]
            accumulated = 0.0
            for j in range(1, k):
                a, b = points[order[j - 1]], points[order[j]]
                accumulated += math.hypot(b[0] - a[0], b[1] - a[1])
                frac = accumulated / run if run else 0.0
                shifts[order[j]] = prev_shift + (shift_end - prev_shift) * frac
            prev_idx, prev_shift, run = idx, shifts[idx], 0.0
        else:
            prev_idx = idx
    return [(x, y + shifts[i]) for i, (x, y) in enumerate(points)]


def build(contours: list[list[tuple[float, float]]], dx: float, dy: float) -> skia.Path:
    path = skia.Path()
    for points in contours:
        if len(points) < 3:
            continue
        path.moveTo(points[0][0] + dx, points[0][1] + dy)
        for x, y in points[1:]:
            path.lineTo(x + dx, y + dy)
        path.close()
    return path


def darken(contours: list[list[tuple[float, float]]], delta: float, shift: float, top: float = 0.0, horiz: float = 0.0) -> list[list[tuple[float, float]]]:
    """纵向加粗：每个点沿「外法线的纵向分量」挪 delta × |n_y| × n_y（横边挪满、竖边不动、斜边按平方衰减），
    整个轮廓再向上平移 shift；top 只把朝上的边（n_y < 0）再向上挪 top × n_y²；horiz 同理按横向分量左右对称加粗。
    CoreGraphics 掩码里观察到的是「上边缘上移 2 × delta、下边缘不动」，等价于对称加粗 delta 加整体上移 delta。"""
    out = []
    for points in contours:
        n = len(points)
        if n < 3 or (delta == 0.0 and shift == 0.0 and top == 0.0 and horiz == 0.0):
            out.append(points)
            continue
        area = 0.5 * sum(points[i][0] * points[(i + 1) % n][1] - points[(i + 1) % n][0] * points[i][1] for i in range(n))
        sign = 1.0 if area > 0 else -1.0
        moved = []
        for i in range(n):
            ax, ay = points[i - 1]
            bx, by = points[i]
            cx, cy = points[(i + 1) % n]
            tx, ty = cx - ax, cy - ay
            norm = math.hypot(tx, ty) or 1.0
            nx = sign * ty / norm
            ny = -sign * tx / norm
            upward = top * ny * ny if ny < 0.0 else 0.0
            moved.append((bx + horiz * nx * abs(nx), by - shift + delta * ny * abs(ny) - upward))
        out.append(moved)
    return out


FIRS = {
    "A 1-2-3-2-1": [1, 2, 3, 2, 1],
    "B 8-77-86": [8, 77, 86, 77, 8],
    "C 0-85-86": [0, 85, 86, 85, 0],
    "D 不滤波": [0, 0, 256, 0, 0],
}


def lcd_alpha(sub: np.ndarray, weights: list[int], bgr: bool) -> np.ndarray:
    """横向三个子采样各当一个通道：先在子采样序列上做 5 抽头有限冲激滤波，再按 Skia 的办法
    （通道值 = 255 − 覆盖率，逐通道 ``(c × c + 128) / 255`` 线性化，取亮度 ``(54r + 183g + 19b) >> 8``）
    把 RGB 掩码转成 A8。Skia 在 macOS 上就是这样从 CoreGraphics 的 LCD 掩码得到 A8 字形位的。"""
    total = sum(weights)
    n = sub.shape[1]
    pad = 4
    padded = np.pad(sub.astype(np.int64), ((0, 0), (pad, pad)))
    filtered = np.zeros((sub.shape[0], n), dtype=np.int64)
    for j, weight in enumerate(weights):
        filtered += weight * padded[:, pad + j - 2: pad + j - 2 + n]
    filtered = np.clip((filtered + total // 2) // total, 0, 255)
    r, g, b = filtered[:, 0::3], filtered[:, 1::3], filtered[:, 2::3]
    if bgr:
        r, b = b, r

    def linear(channel: np.ndarray) -> np.ndarray:
        return ((255 - channel) ** 2 + 128) // 255

    luma = (54 * linear(r) + 183 * linear(g) + 19 * linear(b)) >> 8
    return (255 - luma).astype(np.uint8)


def draw_layer(fit, reference, model, layer: dict, width: int, height: int, snap: str, flat: float) -> np.ndarray:
    """snap 的取值：none（无 hinting 的轮廓，8 段折线）、fine（同上但 32 段）、snap（简化的纵向对齐）、
    ctpath（CoreText 路径接口的轮廓）、dark:<对称>:<上移>（纵向加粗：横边上下各挪「对称」× d、整个轮廓上移
    「上移」× d，d = min(0.0115 × 字号, 0.6)）、top:<系数>（只有朝上的边向上挪「系数」× d，其余不动）、
    lcd:<对称>:<上移>:<只有朝上>（同上两种纵向处理的任意组合，并按横向 3 倍子采样出图，返回 (高, 3 × 宽)）。
    """
    sub = snap.startswith("lcd:")
    if sub:
        dark, shift, top = (float(v) for v in snap.split(":")[1:])
        snap = "none"
    fine = snap == "fine"
    dark = shift = top = horiz = 0.0
    if snap.startswith("dark:"):
        fields = snap.split(":")
        dark, shift = float(fields[1]), float(fields[2])
        horiz = float(fields[3]) if len(fields) > 3 else 0.0
    elif snap.startswith("top:"):
        top = float(snap.split(":", 1)[1])
    if snap.startswith("dark:") or fine or top:
        snap, steps = "none", 32
    else:
        steps = 8
    ctpath = snap == "ctpath"
    snap = snap == "snap"
    surface = skia.Surface(width * (3 if sub else 1), height)
    canvas = surface.getCanvas()
    if sub:
        canvas.scale(3.0, 1.0)
    canvas.clear(skia.ColorTRANSPARENT)
    for seg in layer["segments"]:
        if seg["type"] != "text":
            continue
        paint = skia.Paint(AntiAlias=True, Color=fit.css_color(seg["color"]))
        size = reference.parse_font(seg["font"])[2]
        base_y = float(np.floor(seg["y"] + 0.5))
        for face, synthetic, skew, glyphs in fit.glyph_runs(reference, model, seg["font"], seg["value"]):
            typeface = face.sk_font(size, synthetic, skew)[0].getTypeface()
            font = skia.Font(typeface, size)
            font.setSubpixel(True)
            font.setHinting(skia.FontHinting.kNormal if ctpath else skia.FontHinting.kNone)
            font.setEdging(skia.Font.Edging.kAntiAlias)
            for gid, pen_x in glyphs:
                x = quarter(float(seg["x"] + pen_x))
                glyph_path = font.getPath(gid)
                if glyph_path is None:
                    continue
                if skew:
                    # 合成斜体：y 向下坐标里 X = x − 0.25 × y（Skia 的 skewX 是 −1/4）。
                    glyph_path.transform(skia.Matrix.MakeAll(1.0, -0.25, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0))
                contours = flatten(glyph_path, steps)
                if snap:
                    contours = [snap_contour(c, flat) for c in contours]
                amount = min(0.0115 * size, 0.6)
                if dark or shift or horiz:
                    contours = darken(contours, dark * amount, shift * amount, 0.0, horiz * amount)
                if top:
                    contours = darken(contours, 0.0, 0.0, top * amount)
                canvas.drawPath(build(contours, x, base_y), paint)
    return surface.makeImageSnapshot().toarray()[..., 3]


def tone(coverage: np.ndarray) -> np.ndarray:
    c = np.arange(256, dtype=np.int64)
    lin = ((c * c + 128) // 255).astype(np.int64)
    return (255 - lin[255 - coverage.astype(np.int64)]).astype(np.uint8)


def gamma_tone(coverage: np.ndarray, exponent: float) -> np.ndarray:
    return np.clip(255.0 * (coverage.astype(np.float64) / 255.0) ** exponent + 0.5, 0, 255).astype(np.uint8)


def score(a: np.ndarray, b: np.ndarray) -> dict:
    mask_a, mask_b = a >= 128, b >= 128
    union = int((mask_a | mask_b).sum())
    iou = float((mask_a & mask_b).sum() / union) if union else 1.0
    diff = np.abs(a.astype(np.int32) - b.astype(np.int32))
    return {"iou": iou, "mad": float(diff.mean()), "max": int(diff.max())}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--modes", default="none,snap")
    parser.add_argument("--flat", type=float, default=0.05)
    parser.add_argument("--verbose", default="", help="把这个模式的每一层得分逐行打印出来（看最差的层是多大字号）")
    parser.add_argument("--cases", default=",".join(CASES))
    args = parser.parse_args()
    fit = load("text_raster_fit", MIGRATION / "tools/text-raster-fit.py")
    reference = fit.load_reference()
    model = reference.Model("skia", "skia")
    rows: dict[str, list[dict]] = {}
    for case in args.cases.split(","):
        for dump in sorted((GOLDEN_META / case / "dump").iterdir()):
            layers = json.loads((dump / "geometry.json").read_text(encoding="utf-8"))["texts"]
            for index, layer in enumerate(layers):
                if any(seg["type"] != "text" for seg in layer["segments"]):
                    continue
                png = GOLDEN / case / "dump" / dump.name / f"text_{index}.png"
                if not png.exists():
                    continue
                golden = np.asarray(Image.open(png).convert("RGBA"))[..., 3]
                for mode in args.modes.split(","):
                    linear = draw_layer(fit, reference, model, layer, layer["w"], golden.shape[0], mode, args.flat)
                    if mode.startswith("lcd:"):
                        variants = [(f"{mode} 滤波 {name}{' 反序' if bgr else ''}", lcd_alpha(linear, weights, bgr))
                                    for name, weights in FIRS.items() for bgr in (False, True)]
                    else:
                        variants = tuple((f"{mode} {name}", image) for name, image in
                                         (("线性", linear), ("CG 表", tone(linear))) + tuple(
                                             (f"伽马 {g}", gamma_tone(linear, g)) for g in (0.7, 0.6, 0.5, 0.4)))
                    for name, image in variants:
                        rows.setdefault(name, []).append(score(image, golden))
                    if mode == args.verbose:
                        size = reference.parse_font(layer["segments"][0]["font"])[2]
                        print(f"逐层 {case}/{dump.name}/text_{index} 宽 {layer['w']} 高 {golden.shape[0]} 字号 {size:.2f}："
                              + " | ".join(f"{name} 交并比 {score(image, golden)['iou']:.4f} 平均差 {score(image, golden)['mad']:.3f}"
                                           for name, image in variants if name.endswith(("CG 表", "伽马 0.4"))), flush=True)
    for name, result in sorted(rows.items(), key=lambda item: -np.median([r["iou"] for r in item[1]])):
        ious = sorted(r["iou"] for r in result)
        print(f"{name:22s} 交并比 min {ious[0]:.4f} 中位 {ious[len(ious) // 2]:.4f} 最高 {ious[-1]:.4f}；"
              f"平均差 max {max(r['mad'] for r in result):.3f}；最大差 max {max(r['max'] for r in result)}；"
              f"全同 {sum(1 for r in result if r['max'] == 0)}/{len(result)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
