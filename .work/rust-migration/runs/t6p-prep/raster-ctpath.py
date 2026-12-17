#!/usr/bin/env python3
"""假如已经有了 CoreText「纵向 hint 过的轮廓」，纯路径填充能离黄金多近。

做法：按 Skia ``generatePath`` 的做法向 CoreText 要路径（变换 ``T × scale(4, 1)``：横向放大 4 倍再缩回等于去掉横向
hint，纵向保留 hint），然后**不取 CoreGraphics 的掩码**，改用 skia-python 的普通抗锯齿路径填充画出来（这就是
Rust 里 tiny-skia 一类纯 Rust 光栅器要做的事），再套 CoreGraphics 的线性化加亮度公式，对黄金打分。

结论的读法：这里的分数是「纯 Rust 光栅器在纵向 hinting 完全正确的前提下的上限」。分数高，说明要攻的只剩纵向
hinting 本身；分数低，说明掩码还藏着别的东西（stem darkening、LCD 平滑滤波之类）。

用法（仓库根目录）::

    uv run --with uharfbuzz --with fonttools --with numpy --with skia-python --with pillow \\
        --with pyobjc-framework-Quartz --with pyobjc-framework-CoreText python3 \\
        .work/rust-migration/runs/t6p-prep/raster-ctpath.py
"""

from __future__ import annotations

import ctypes
import ctypes.util
import importlib.util
import json
import sys
from pathlib import Path

import numpy as np
import objc
import Quartz
import skia
from CoreFoundation import CFURLCreateWithFileSystemPath, kCFURLPOSIXPathStyle
from CoreText import (CTFontCreatePathForGlyph, CTFontManagerCreateFontDescriptorsFromURL,
                      CTFontCreateWithFontDescriptor, CTFontDescriptorCopyAttribute, kCTFontNameAttribute)
from PIL import Image

MIGRATION = Path(__file__).resolve().parents[2]
GOLDEN = MIGRATION / "golden"
GOLDEN_META = MIGRATION / "golden-meta"
CASES = ["default", "temp-italic-color", "temp-center", "field-sign-custom", "field-iso-red-big"]
LIB = ctypes.cdll.LoadLibrary(ctypes.util.find_library("CoreText"))


class Aff(ctypes.Structure):
    _fields_ = [(name, ctypes.c_double) for name in ("a", "b", "c", "d", "tx", "ty")]


CREATE_PATH = LIB.CTFontCreatePathForGlyph
CREATE_PATH.restype = ctypes.c_void_p
CREATE_PATH.argtypes = [ctypes.c_void_p, ctypes.c_uint16, ctypes.POINTER(Aff)]


def load(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class CoreTextFaces:
    """按 (字体文件, 字面在集合里的序号, 字号) 建 CoreText 字体。"""

    def __init__(self) -> None:
        self.cache: dict[tuple, object] = {}

    def font(self, face, size: float):
        key = (str(face.path), face.index, size)
        if key not in self.cache:
            url = CFURLCreateWithFileSystemPath(None, str(face.path), kCFURLPOSIXPathStyle, False)
            descriptors = CTFontManagerCreateFontDescriptorsFromURL(url)
            wanted = face.tt["name"].getDebugName(6)
            chosen = next(d for d in descriptors
                          if str(CTFontDescriptorCopyAttribute(d, kCTFontNameAttribute)) == wanted)
            self.cache[key] = CTFontCreateWithFontDescriptor(chosen, size, None)
        return self.cache[key]


def hinted_skia_path(ctfont, gid: int, skew: bool) -> skia.Path | None:
    """CoreText 纵向 hint 过的轮廓 → skia 路径（y 翻转成向下，x 除回 4）。"""
    text = Aff(1.0, 0.0, 0.25 if skew else 0.0, 1.0, 0.0, 0.0)
    scale = Aff(4.0, 0.0, 0.0, 1.0, 0.0, 0.0)
    xform = Aff(text.a * scale.a + text.b * scale.c, text.a * scale.b + text.b * scale.d,
                text.c * scale.a + text.d * scale.c, text.c * scale.b + text.d * scale.d, 0.0, 0.0)
    raw = CREATE_PATH(ctypes.c_void_p(objc.pyobjc_id(ctfont)), gid, ctypes.byref(xform))
    if not raw:
        return None
    path = skia.Path()
    state = {"last": (0.0, 0.0)}

    def apply(_info, element):
        kind, points = int(element.type), element.points
        if kind == 1:    # 移动
            path.moveTo(points[0].x / 4.0, -points[0].y)
            state["last"] = (points[0].x / 4.0, -points[0].y)
        elif kind == 2:  # 直线
            path.lineTo(points[0].x / 4.0, -points[0].y)
            state["last"] = (points[0].x / 4.0, -points[0].y)
        elif kind == 3:  # 二次
            path.quadTo(points[0].x / 4.0, -points[0].y, points[1].x / 4.0, -points[1].y)
            state["last"] = (points[1].x / 4.0, -points[1].y)
        elif kind == 4:  # 三次
            path.cubicTo(points[0].x / 4.0, -points[0].y, points[1].x / 4.0, -points[1].y,
                         points[2].x / 4.0, -points[2].y)
            state["last"] = (points[2].x / 4.0, -points[2].y)
        elif kind == 5:  # 闭合
            path.close()
            if state["last"] != (0.0, 0.0):
                path.moveTo(state["last"][0], state["last"][1])
        return None

    Quartz.CGPathApply(objc.objc_object(c_void_p=raw), None, apply)
    return path


def draw(fit, reference, model, faces, layer: dict, width: int, height: int) -> np.ndarray:
    surface = skia.Surface(width, height)
    canvas = surface.getCanvas()
    canvas.clear(skia.ColorTRANSPARENT)
    for seg in layer["segments"]:
        if seg["type"] != "text":
            continue
        paint = skia.Paint(AntiAlias=True, Color=fit.css_color(seg["color"]))
        size = reference.parse_font(seg["font"])[2]
        base_y = float(np.floor(seg["y"] + 0.5))
        for face, synthetic, skew, glyphs in fit.glyph_runs(reference, model, seg["font"], seg["value"]):
            ctfont = faces.font(face, size)
            for gid, pen_x in glyphs:
                path = hinted_skia_path(ctfont, gid, skew)
                if path is None:
                    continue
                x = float(np.floor((seg["x"] + pen_x) * 4.0 + 0.5) / 4.0)
                path.offset(x, base_y)
                canvas.drawPath(path, paint)
    return surface.makeImageSnapshot().toarray()[..., 3]


def tone(coverage: np.ndarray) -> np.ndarray:
    c = np.arange(256, dtype=np.int64)
    lin = ((c * c + 128) // 255).astype(np.int64)
    return (255 - lin[255 - coverage.astype(np.int64)]).astype(np.uint8)


def score(a: np.ndarray, b: np.ndarray) -> dict:
    mask_a, mask_b = a >= 128, b >= 128
    union = int((mask_a | mask_b).sum())
    iou = float((mask_a & mask_b).sum() / union) if union else 1.0
    diff = np.abs(a.astype(np.int32) - b.astype(np.int32))
    return {"iou": iou, "mad": float(diff.mean()), "max": int(diff.max())}


def main() -> int:
    fit = load("text_raster_fit", MIGRATION / "tools/text-raster-fit.py")
    reference = fit.load_reference()
    model = reference.Model("skia", "skia")
    faces = CoreTextFaces()
    rows: dict[str, list[dict]] = {}
    for case in CASES:
        for dump in sorted((GOLDEN_META / case / "dump").iterdir()):
            layers = json.loads((dump / "geometry.json").read_text(encoding="utf-8"))["texts"]
            for index, layer in enumerate(layers):
                if any(seg["type"] != "text" for seg in layer["segments"]):
                    continue
                png = GOLDEN / case / "dump" / dump.name / f"text_{index}.png"
                if not png.exists():
                    continue
                golden = np.asarray(Image.open(png).convert("RGBA"))[..., 3]
                linear = draw(fit, reference, model, faces, layer, layer["w"], golden.shape[0])
                for name, image in (("hint 过的轮廓 + 线性", linear), ("hint 过的轮廓 + 加色调", tone(linear))):
                    rows.setdefault(name, []).append(score(image, golden))
    for name, result in rows.items():
        ious = sorted(r["iou"] for r in result)
        print(f"{name:22s} 交并比 min {ious[0]:.4f} 中位 {ious[len(ious) // 2]:.4f} 最高 {ious[-1]:.4f}；"
              f"平均差 max {max(r['mad'] for r in result):.3f}；最大差 max {max(r['max'] for r in result)}；"
              f"全同 {sum(1 for r in result if r['max'] == 0)}/{len(result)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
