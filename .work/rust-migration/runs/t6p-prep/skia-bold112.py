#!/usr/bin/env python3
"""照 Skia m112 的流程在 skia-python（Skia m144）上重画合成粗体，看 alpha 能不能与黄金逐像素相同。

背景：Skia 直接画常规文字已经与黄金逐像素相同（skia-parity.py）；合成粗体用 Skia 现成的开关对不上，
原因从 m112 源码看清了（SkScalerContext.cpp）：

- `MakeRecAndEffects`：合成粗体 = 把画笔改成「描边加填充」，线宽 = 字号 × 系数（9 像素以下 1/24，
  36 像素以上 1/32，中间线性），斜接连接，斜接限 4；
- `internalGetPath`：字形路径先按亚像素相位平移，再描边；
- `getImage` → `GenerateImageFromPath`：A8 且带「从 LCD 生成」标记时，路径按横向 4 倍的分辨率光栅化
  （矩阵 x' = 4x − 4(left + 1)，y' = y − top），再由 `pack4xHToMask` 做横向 FIR 滤波取 r、g、b，
  A8 取 (r + g + b) / 3，然后套源色的亮度表（fG）。

这个探针照这三步做：路径与描边用 Skia 的（`Font.getPath`、`Paint.getFillPath`，分辨率比例 1），4 倍横向的
光栅化用 Skia 的 A8 表面，FIR、取平均、套表在 numpy 里按源码逐位复刻。常规文字仍交给 Skia 直接画。
只比较 alpha（RGB 的合成舍入另说）；含图标段的层只比图标矩形以外的像素。

用法（仓库根目录）::

    uv run --with uharfbuzz --with fonttools --with numpy --with skia-python --with pillow python3 \\
        .work/rust-migration/runs/t6p-prep/skia-bold112.py [--ratio m112|m144] [--verbose]
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import sys
from pathlib import Path

import numpy as np
import skia
from PIL import Image

HERE = Path(__file__).resolve().parent
MIGRATION = HERE.parents[1]
GOLDEN = MIGRATION / "golden"
GOLDEN_META = MIGRATION / "golden-meta"

# pack4xHToMask 的三组 FIR 系数（SkScalerContext.cpp，m112），每像素 4 个采样、共 3 个像素的窗口。
FIR = np.array(
    [
        [0x03, 0x0B, 0x1C, 0x33, 0x40, 0x39, 0x24, 0x10, 0x05, 0x01, 0x00, 0x00],
        [0x00, 0x02, 0x08, 0x16, 0x2B, 0x3D, 0x3D, 0x2B, 0x16, 0x08, 0x02, 0x00],
        [0x00, 0x00, 0x01, 0x05, 0x10, 0x24, 0x39, 0x40, 0x33, 0x1C, 0x0B, 0x03],
    ],
    dtype=np.int64,
)


def load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def to_luma(v: float) -> float:
    return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4


def from_luma(luma: float) -> float:
    return luma * 12.92 if luma <= 0.0031308 else 1.055 * luma ** (1 / 2.4) - 0.055


def mask_table(src_i: int) -> np.ndarray:
    """Skia 的 ``SkTMaskGamma_build_correcting_lut``（对比度 0，sRGB）。返回 256 项的 uint8 查找表。"""
    src = src_i / 255.0
    dst = 1.0 - src
    lin_src, lin_dst = to_luma(src), to_luma(dst)
    table = np.empty(256, dtype=np.uint8)
    for i in range(256):
        raw = i / 255.0
        srca = raw + (1.0 - raw) * 0.0 * raw
        if abs(src - dst) < 1 / 256:
            table[i] = round(255 * srca)
            continue
        lin_out = lin_src * srca + (1 - srca) * lin_dst
        table[i] = round(255 * (from_luma(lin_out) - dst) / (src - dst))
    return table


def table_index(argb: int) -> int:
    """选档规则（probes/lut-probe 用 240 种颜色实测定下）：每个通道只取高两位，按 3 位展开，再按亮度公式取高三位。"""
    r, g, b = (argb >> 16) & 255, (argb >> 8) & 255, argb & 255
    q = lambda x: (x << 5) | (x << 2) | (x >> 1)
    return (54 * q(r >> 6) + 183 * q(g >> 6) + 19 * q(b >> 6)) >> 13


def pack4x(src: np.ndarray, out_width: int, table: np.ndarray) -> np.ndarray:
    """``pack4xHToMask`` 的 A8 分支：输入是 (高, 宽×4 − 8) 的覆盖率，输出 (高, 宽)。"""
    height = src.shape[0]
    # 第 i 列的窗口是采样 [4i − 8, 4i + 4)：补 8 个零后下标正好是 [4i, 4i + 12)。右边补 20 个零给最后一列的窗口
    # （源码里是把越界的采样截掉）。
    padded = np.zeros((height, src.shape[1] + 28), dtype=np.int64)
    padded[:, 8 : 8 + src.shape[1]] = src
    out = np.empty((height, out_width), dtype=np.uint8)
    for i in range(out_width):
        window = padded[:, 4 * i : 4 * i + 12]
        assert window.shape[1] == 12, window.shape
        fir = np.stack([window @ FIR[c] for c in range(3)], axis=-1) // 0x100
        fir = np.minimum(fir, 255)
        alpha = fir.sum(axis=-1) // 3
        out[:, i] = table[alpha]
    return out


def make_font(typeface, size: float, skew: bool, reference) -> skia.Font:
    font = skia.Font(typeface, size)
    font.setSubpixel(True)
    font.setHinting(skia.FontHinting.kNormal)
    font.setEdging(skia.Font.Edging.kAntiAlias)
    font.setSkewX(reference.SYNTHETIC_ITALIC_SKEW if skew else 0.0)
    return font


def render(par, fit, reference, model, layer: dict, width: int, height: int, ratio: str) -> np.ndarray:
    """画出图层，返回 alpha 通道（0 到 255 的 float，行主序）。"""
    surface = skia.Surface(width, height)
    canvas = surface.getCanvas()
    canvas.clear(skia.ColorTRANSPARENT)
    alpha = np.zeros((height, width), dtype=np.float64)
    for seg in layer["segments"]:
        if seg["type"] != "text":
            continue
        color = fit.css_color(seg["color"])
        size = reference.parse_font(seg["font"])[2]
        table = mask_table((lambda k: (k << 5) | (k << 2) | (k >> 1))(table_index(color)))
        baseline = float(np.floor(seg["y"] + 0.5))
        for face, synthetic, skew, glyphs in fit.glyph_runs(reference, model, seg["font"], seg["value"]):
            if not glyphs:
                continue
            font = make_font(face.sk_font(size, synthetic, skew)[0].getTypeface(), size, skew, reference)
            if not synthetic:
                builder = skia.TextBlobBuilder()
                builder.allocRunPos(font, [gid for gid, _ in glyphs], [skia.Point(float(pen_x), 0.0) for _, pen_x in glyphs])
                canvas.drawTextBlob(builder.make(), seg["x"], baseline, skia.Paint(AntiAlias=True, Color=color))
                continue
            k = par.bold_ratio(size) if ratio == "m112" else 1 / 32
            stroke_width = size * k
            stroke = skia.Paint(AntiAlias=True, Color=skia.ColorWHITE)
            stroke.setStyle(skia.Paint.kStrokeAndFill_Style)
            stroke.setStrokeWidth(stroke_width)
            stroke.setStrokeJoin(skia.Paint.kMiter_Join)
            stroke.setStrokeMiter(4.0)
            fill = skia.Paint(AntiAlias=True, Color=skia.ColorWHITE)
            for gid, pen_x in glyphs:
                path = font.getPath(gid)
                if path is None or path.isEmpty():
                    continue
                # 亚像素相位：落点先加 1/8 再取整，分数部分按四分之一像素向下取整。
                gx = np.float32(seg["x"]) + pen_x
                base = float(np.floor(gx + 0.125))
                phase = float(np.floor((gx + 0.125 - base) * 4)) / 4
                path = skia.Path(path)
                path.offset(base + phase, baseline)
                stroked = skia.Path()
                if not stroke.getFillPath(path, stroked, None, 1.0):
                    continue
                bounds = stroked.getBounds()
                pad = 2.0
                mask_left = int(np.floor(bounds.left() - pad)) - 1
                mask_top = int(np.floor(bounds.top() - pad))
                mask_w = int(np.ceil(bounds.right() + pad)) + 1 - mask_left
                mask_h = int(np.ceil(bounds.bottom() + pad)) - mask_top
                sample_w = (mask_w - 2) * 4
                info = skia.ImageInfo.Make(sample_w, mask_h, skia.kAlpha_8_ColorType, skia.kPremul_AlphaType)
                a8 = skia.Surface.MakeRaster(info)
                c8 = a8.getCanvas()
                c8.clear(skia.ColorTRANSPARENT)
                c8.setMatrix(skia.Matrix.MakeAll(4, 0, -(mask_left + 1) * 4, 0, 1, -mask_top, 0, 0, 1))
                c8.drawPath(stroked, fill)
                samples = a8.makeImageSnapshot().toarray().astype(np.int64)
                mask = pack4x(samples, mask_w, table).astype(np.float64) / 255.0
                y0, x0 = max(0, mask_top), max(0, mask_left)
                y1, x1 = min(height, mask_top + mask_h), min(width, mask_left + mask_w)
                if y1 <= y0 or x1 <= x0:
                    continue
                piece = mask[y0 - mask_top : y1 - mask_top, x0 - mask_left : x1 - mask_left]
                alpha[y0:y1, x0:x1] = piece + alpha[y0:y1, x0:x1] * (1.0 - piece)
    regular = surface.makeImageSnapshot().toarray()[..., 3].astype(np.float64) / 255.0
    return np.rint((alpha + regular * (1.0 - alpha)) * 255).astype(np.int32)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--ratio", choices=("m112", "m144"), default="m112", help="合成粗体的线宽系数")
    parser.add_argument("--verbose", action="store_true")
    args = parser.parse_args()

    par = load_module("skia_parity", HERE / "skia-parity.py")
    fit = par.load_fit()
    reference = fit.load_reference()
    model = reference.Model("skia", "skia")
    rows = {"合成粗体 36 像素以上": [], "合成粗体 36 像素以下": []}
    for case in par.CASES:
        for dump in sorted((GOLDEN_META / case / "dump").iterdir()):
            png_dir = GOLDEN / case / "dump" / dump.name
            layers = json.loads((GOLDEN_META / case / "dump" / dump.name / "geometry.json").read_text(encoding="utf-8"))["texts"]
            for index, layer in enumerate(layers):
                png = png_dir / f"text_{index}.png"
                if not png.exists():
                    continue
                bold_sizes = [
                    reference.parse_font(seg["font"])[2]
                    for seg in layer["segments"] if seg["type"] == "text"
                    for run in fit.glyph_runs(reference, model, seg["font"], seg["value"]) if run[1]
                ]
                if not bold_sizes:
                    continue
                golden = np.asarray(Image.open(png).convert("RGBA"))
                height, width = golden.shape[:2]
                ours = render(par, fit, reference, model, layer, width, height, args.ratio)
                keep = ~par.icon_mask(layer, width, height)
                diff = np.abs(ours - golden[..., 3].astype(np.int32))[keep]
                ma, mb = ours[keep] >= 128, golden[..., 3][keep] >= 128
                union = int((ma | mb).sum())
                result = {
                    "exact": int(diff.max()) == 0,
                    "iou": float((ma & mb).sum() / union) if union else 1.0,
                    "mad": float(diff.mean()),
                    "max": int(diff.max()),
                    "n1": int((diff == 1).sum()),
                    "n": int(diff.size),
                }
                kind = "合成粗体 36 像素以上" if min(bold_sizes) >= 36 else "合成粗体 36 像素以下"
                rows[kind].append(result)
                if args.verbose or not result["exact"]:
                    print(f"  {case}/{dump.name}/text_{index}  {bold_sizes}  {result}")
    print(f"线宽系数：{args.ratio}")
    for kind, items in rows.items():
        if not items:
            continue
        ious = sorted(r["iou"] for r in items)
        print(f"{kind}：{len(items)} 层；alpha 逐像素全同 {sum(r['exact'] for r in items)}；"
              f"交并比 min {ious[0]:.4f} 中位 {ious[len(ious) // 2]:.4f}；alpha 平均绝对差 max {max(r['mad'] for r in items):.4f}；"
              f"alpha 最大差 max {max(r['max'] for r in items)}；差 1 的像素共 {sum(r['n1'] for r in items)} 个（比较像素共 {sum(r['n'] for r in items)} 个）")
    return 0


if __name__ == "__main__":
    sys.exit(main())
