#!/usr/bin/env python3
"""图标（SVG）的正式对照脚本。规则来自 Chromium 112 的 ``SVGImage::DrawInternal``（svg_image.cc 第 550–576 行）：
先按 SVG 的自然尺寸录绘制记录，再 ``concat(RectToRect(src_rect, dst_rect))`` 后 ``drawPicture``。也就是路径在
目标坐标空间里带小数平移直接做解析抗锯齿，没有中间位图、没有重采样。

- 没有 viewBox 的 SVG：用户坐标就是自然尺寸坐标（根元素 width/height），整个内容非均匀拉伸到 w × h。
- 有 viewBox 的 SVG：先在取整后的自然尺寸视口里按 preserveAspectRatio 摆好，再整体映射到 w × h。

这里用 resvg（tiny-skia 解析抗锯齿）按等价的 viewBox 画：目标画布从 ``floor(y)`` 起、共 ``h + 1`` 行，
viewBox 原点纵向相应上移，preserveAspectRatio 取 none，使每个设备行的缩放仍是 h / 自然高。

用法（仓库根目录）::

    uv run --with resvg-py --with numpy --with pillow python3 .work/rust-migration/runs/t6c-prep/icon-fit6.py [--verbose] [--dump]
"""

from __future__ import annotations

import io
import json
import re
import sys
from pathlib import Path

import numpy as np
import resvg_py
from PIL import Image

MIGRATION = Path(__file__).resolve().parents[2]
REPO = MIGRATION.parents[1]
LOGO_DIR = REPO / "dist-electron" / "web" / "logo"
PT = 96.0 / 72.0


def length(root: str, key: str) -> float:
    value = re.search(rf'\b{key}="([^"]+)"', root).group(1)
    return float(value.rstrip("pt")) * (PT if value.endswith("pt") else 1.0)


def viewbox(root: str) -> tuple[float, float, float, float, float]:
    """算出等价的 viewBox（原点、宽、高）与 ``scale``：用户坐标 (u, v) 先按 ``(u · scale + offset)`` 摆进取整后的
    自然尺寸视口，再映射到 w × h。没有 viewBox 时 scale = 1、原点为 0。"""
    width, height = length(root, "width"), length(root, "height")
    if not (box := re.search(r'viewBox="([^"]+)"', root)):
        return (0.0, 0.0, width, height, 1.0)
    vb = tuple(float(v) for v in box.group(1).replace(",", " ").split())
    # 视口取整（gfx::ToRoundedSize），缺省 preserveAspectRatio 是 xMidYMid meet，这里只处理 meet。
    viewport_w, viewport_h = float(round(width)), float(round(height))
    scale = min(viewport_w / vb[2], viewport_h / vb[3])
    offset_x, offset_y = (viewport_w - vb[2] * scale) / 2, (viewport_h - vb[3] * scale) / 2
    return (vb[0] - offset_x / scale, vb[1] - offset_y / scale, width / scale, height / scale, scale)


def render(svg: str, w: int, h: int, x: float, y: float, rows: int) -> np.ndarray:
    """按 Chromium 的映射画图标：画布从 ``floor(y)`` 起、``rows`` 行、``w`` 列（x 恒为整数，所以横向不用偏移）。
    最后套上 SVG 根视口的裁剪：它在变换之后生效，是个抗锯齿矩形，上下不满一行的覆盖率按 1/4 量化
    （实测：y 的小数 0.66 时顶行乘 0.25、底行乘 0.75）。"""
    root = re.search(r"<svg\b[^>]*>", svg).group(0)
    u0, v0, span_u, _, scale = viewbox(root)
    # Chromium 用取整后的自然尺寸（SVGImage::intrinsic_size_ 是 RoundedLayoutSize）做视口和源矩形。
    natural_h = float(round(length(root, "height")))
    # 设备行 py（相对画布顶行 floor(y)）= (v - v0) · scale · h / natural_h + (y - top)，换算成 resvg 的 viewBox 原点与高度。
    top = np.floor(y)
    frac = y - top
    origin_v = v0 - frac * natural_h / (scale * h)
    span_v = natural_h * rows / (scale * h)
    new_root = re.sub(r"\s(viewBox|preserveAspectRatio|width|height)=\"[^\"]*\"", "", root)[:-1]
    new_root += (f' viewBox="{u0} {origin_v} {span_u} {span_v}" preserveAspectRatio="none" '
                 f'width="{w}" height="{rows}">')
    patched = svg.replace(root, new_root, 1)
    png = resvg_py.svg_to_bytes(svg_string=patched, width=w, height=rows)
    alpha = np.asarray(Image.open(io.BytesIO(bytes(png))).convert("RGBA"))[..., 3].astype(np.float64)
    if frac > 0 and rows == h + 1:
        alpha[0] *= round((1.0 - frac) * 4) / 4
        alpha[h] *= round(frac * 4) / 4
    return alpha


def score(ours: np.ndarray, golden: np.ndarray) -> dict:
    a, b = np.rint(ours).astype(np.int32), golden.astype(np.int32)
    union = int(((a >= 128) | (b >= 128)).sum())
    diff = np.abs(a - b)
    nonzero = max(1, int(((a > 0) | (b > 0)).sum()))
    return {"全同": bool((diff == 0).all()), "iou": float(((a >= 128) & (b >= 128)).sum() / union) if union else 1.0,
            "mad": float(diff.sum()) / nonzero, "max": int(diff.max()), "n16": int((diff > 16).sum()),
            "hist": np.array([(diff == 0).sum(), (diff == 1).sum(), (diff == 2).sum(), ((diff >= 3) & (diff <= 5)).sum(),
                              ((diff >= 6) & (diff <= 16)).sum(), ((diff >= 17) & (diff <= 64)).sum(), (diff > 64).sum()])}


def main() -> int:
    verbose, dump = "--verbose" in sys.argv, "--dump" in sys.argv
    totals: list[dict] = []
    count = 0
    for geometry in sorted((MIGRATION / "golden-meta").glob("*/dump/*/geometry.json")):
        # 路径是 golden-meta/<用例>/dump/<夹具>/geometry.json。
        case, fixture = geometry.parents[2].name, geometry.parents[0].name
        layers = json.loads(geometry.read_text(encoding="utf-8"))["texts"]
        for index, layer in enumerate(layers):
            for seg in (s for s in layer["segments"] if s["type"] == "img"):
                count += 1
                png = MIGRATION / "golden" / case / "dump" / fixture / f"text_{index}.png"
                if not png.exists():
                    continue
                golden = np.asarray(Image.open(png).convert("RGBA"))[..., 3].astype(np.float64)
                x, y, w, h = (float(seg[key]) for key in ("x", "y", "w", "h"))
                if x != int(x) or w != int(w) or h != int(h) or w == 0 or h == 0:
                    print(f"不是整数或为零：{case}/{fixture}/text_{index} x {x} w {w} h {h}")
                    continue
                svg_path = LOGO_DIR / Path(seg["src"]).name
                top = int(np.floor(y))
                rows = int(h) + (1 if y > top else 0)
                bottom = min(golden.shape[0], top + rows)
                crop = golden[top:bottom, int(x):int(x) + int(w)]
                try:
                    ours = render(svg_path.read_text(encoding="utf-8"), int(w), int(h), x, y, crop.shape[0])
                except ValueError as error:
                    print(f"resvg 报错（{error}）：{case}/{fixture}/text_{index} {svg_path.name} {w}×{h}")
                    continue
                result = score(ours, crop)
                result["label"] = f"{case}/{fixture}/text_{index} {svg_path.name} {w:g}×{h:g} y {y:g}"
                totals.append(result)
                if verbose:
                    print(f"  {result['label']:100s} 交并比 {result['iou']:.4f} 平均差 {result['mad']:.3f} 最大差 {result['max']} 超16 {result['n16']}")
                if dump:
                    folder = MIGRATION / "runs" / "t6c-prep" / "icon-dump2" / f"{case}-{fixture}-text_{index}"
                    folder.mkdir(parents=True, exist_ok=True)
                    Image.fromarray(np.rint(crop).astype(np.uint8), "L").save(folder / "golden.png")
                    Image.fromarray(np.rint(ours).astype(np.uint8), "L").save(folder / "ours.png")
    ious = sorted(row["iou"] for row in totals)
    mads = sorted(row["mad"] for row in totals)
    hist = sum(row["hist"] for row in totals)
    total = int(hist.sum())
    print(f"图标段 {count} 个，比了 {len(totals)} 个。")
    print(f"  全同 {sum(row['全同'] for row in totals)}；交并比 min {ious[0]:.4f} 中位 {ious[len(ious) // 2]:.4f}；"
          f"平均绝对差（按非零面积归一）min {mads[0]:.3f} 中位 {mads[len(mads) // 2]:.3f} max {mads[-1]:.3f}；"
          f"最大差 max {max(row['max'] for row in totals)}")
    print(f"  逐像素差值分布（共 {total} 像素）：0 → {hist[0]}，1 → {hist[1]}，2 → {hist[2]}，3–5 → {hist[3]}，6–16 → {hist[4]}，"
          f"17–64 → {hist[5]}，超过 64 → {hist[6]}")
    print("  平均绝对差最大的 6 个：")
    for row in sorted(totals, key=lambda row: -row["mad"])[:6]:
        print(f"    平均差 {row['mad']:.3f} 交并比 {row['iou']:.4f} 最大差 {row['max']}  {row['label']}")
    print("  按图标汇总（同名的 -b/-w 合并）：")
    by_logo: dict[str, list[dict]] = {}
    for row in totals:
        by_logo.setdefault(re.sub(r"^.*? ([a-z]+)-[bw]\.svg .*$", r"\1", row["label"]), []).append(row)
    for logo, rows in sorted(by_logo.items(), key=lambda item: -max(r["mad"] for r in item[1])):
        hist_logo = sum(row["hist"] for row in rows)
        print(f"    {logo:11s} {len(rows):3d} 段  平均差中位 {sorted(r['mad'] for r in rows)[len(rows) // 2]:.3f} 最大 {max(r['mad'] for r in rows):.3f}  "
              f"交并比最低 {min(r['iou'] for r in rows):.4f}  全同 {sum(r['全同'] for r in rows):3d}  "
              f"差值 {int(hist_logo.sum())} 像素：1–2 {int(hist_logo[1] + hist_logo[2])}，3–16 {int(hist_logo[3] + hist_logo[4])}，17–64 {int(hist_logo[5])}，超过 64 {int(hist_logo[6])}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
