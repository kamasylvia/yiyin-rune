#!/usr/bin/env python3
"""文字测量与分段几何的参考模型（T6）。

用 HarfBuzz 与字体文件里的轮廓复现 canvas 的 ``measureText`` 与遗留 ``createTextImg`` 的分段几何：
对黄金语料里每个文字图层的每一段预测 ``x``、``y``、``w``、``h``，再与转储逐项比较。

它不是产品代码。用途有两个：一是在派遣 T6 之前把字体匹配的规则钉死——选哪个字面、有效字号怎么取、
缺字回退到哪里、墨迹框怎么算——把结论写进任务书；二是 T6 实现出来之后，作为与实现互相印证的第二条路
（实现出自 omp，参考模型出自评审人，两者都等于黄金才算对上）。

需要本机有系统的 PingFang（按需下载的字体资源）与 Menlo，只在 macOS 上能跑。用法（仓库根目录）::

    uv run --with uharfbuzz --with fonttools --with numpy --with skia-python python3 \
        .work/rust-migration/tools/text-reference.py --bounds skia --size f32-trunc --embolden skia \
        [--golden-root .work/rust-migration/golden-meta] [--case 用例名] [--json 输出路径] [--verbose]

结论已经跑出来了，缺省之外的三个开关就是定稿的取法：墨迹框走 Skia 路径（``--bounds skia``）、字号 float32 截断
（``--size f32-trunc``）、合成粗体按 Skia 描边取框（``--embolden skia``）。不带这三个开关是当初的候选取法，留作对照。

墨迹框有四种取法，用 ``--bounds`` 切换：``tight``（曲线的真实极值）、``control``（把控制点也算进去）、
``header``（字体文件 ``glyf`` 表头里记的框）、``skia``（Skia 取路径后 ``getBounds()``，也就是 Blink 在 macOS 上的做法）。
"""

from __future__ import annotations

import argparse
import glob
import io
import json
import math
import re
import sys
import tempfile
import unicodedata
from collections import Counter
from pathlib import Path

import numpy as np
import uharfbuzz as hb
from fontTools.pens.basePen import BasePen
from fontTools.ttLib import TTFont

try:
    import skia
except ImportError:  # skia-python 是可选依赖，只有 --bounds skia 用得到
    skia = None

REPO = Path(__file__).resolve().parents[3]
BOUNDS = ("tight", "control", "header", "skia")
SAMPLE_WITH_IMG = "QOSyYtl709"
SAMPLE_ICON = "QSOPNYuiyl90"
# 合成斜体的错切系数。Blink 给 Skia 的值是 -1/4，Skia 的错切矩阵是 x' = x + k·y（y 向下为正）。
SYNTHETIC_ITALIC_SKEW = -0.25
EMBOLDEN_MODES = ("none", "skia")
TOL = 2e-4


def fake_bold_outset(size: float) -> float:
    """合成粗体每侧的外扩量，单位像素。

    Skia 的做法是把字形轮廓描边后再填充，描边宽度 = 字号 × 系数（SkTextFormatParams.h：
    字号 9 以下取 1/24，36 以上取 1/32，中间线性），所以平直边缘向外伸描边宽度的一半。
    斜接的尖角伸得更多，这里不管它。
    """
    if size <= 9:
        scale = 1 / 24
    elif size >= 36:
        scale = 1 / 32
    else:
        scale = 1 / 24 + (size - 9) / 27 * (1 / 32 - 1 / 24)
    return size * scale / 2

# 应用里的字体名 → 文件，以及这个族里有哪些字重、各是文件里的第几个字面。
# 内置字体只有常规字面；PingFang SC 是系统字体集合，粗体按 CSS 字重匹配落到第 11 号字面（Semibold）。
FAMILIES = {
    "春风楷": (REPO / "web/assets/font/春风楷.ttf", {400: 0}),
    "千图小兔": (REPO / "web/assets/font/千图小兔体.ttf", {400: 0}),
    "FrederickatheGreat": (REPO / "web/assets/font/FrederickatheGreat.ttf", {400: 0}),
    "Neoneon": (REPO / "web/assets/font/Neoneon.otf", {400: 0}),
    "PingFang SC": ("PingFang.ttc", {100: 23, 200: 19, 300: 15, 400: 3, 500: 7, 600: 11}),
}
# 两个族里都没有的字，浏览器向系统要（CoreText 的字体级联）。这里登记语料里实际落到系统字体的字。
FALLBACK = {"ℤ": "Menlo.ttc"}
# 回退字体按基准字体的字重与倾斜取字面：Blink 拿到回退字族后，按基准的粗体、斜体向这个字族再要一次变体，
# 变体覆盖该字就用它；变体不够粗（或不够斜）时再叠合成粗体（或合成斜体）。键是 (粗, 斜)，值是文件里第几号字面。
FALLBACK_FACES = {"Menlo.ttc": {(False, False): 0, (True, False): 1, (False, True): 2, (True, True): 3}}
# 字重不到这个数的字面配不上 `bold`，浏览器会合成粗体。
BOLD_WEIGHT = 600


def system_font(name: str) -> Path:
    hits = sorted(glob.glob(f"/System/Library/Fonts/**/{name}", recursive=True))
    hits += sorted(glob.glob(f"/System/Library/AssetsV2/**/AssetData/{name}", recursive=True))
    if not hits:
        raise SystemExit(f"找不到系统字体 {name}")
    return Path(hits[0])


SIZE_MODES = ("string-trunc", "raw", "round2", "f32-trunc")


def effective_size(text: str, mode: str = "string-trunc") -> float:
    """字体串里的字号怎么变成有效字号。四种候选取法，哪种与转储全等哪种就是浏览器的做法：

    - ``string-trunc``：按十进制字符串截到两位小数（``22.022`` → 22.02，``30.0299…`` → 30.02）
    - ``raw``：原值不动
    - ``round2``：四舍五入到两位小数
    - ``f32-trunc``：先转 float32，再做 float32 乘法后向下取整到两位小数
    """
    size = float(text)
    if mode == "raw":
        return size
    if mode == "round2":
        return math.floor(size * 100 + 0.5) / 100
    if mode == "f32-trunc":
        return float(math.floor(float(np.float32(np.float32(size) * np.float32(100)))) / 100)
    whole, _, frac = text.partition(".")
    return float(f"{whole}.{frac[:2]}")


SIZE_MODE = "string-trunc"
# 老式 kern 表（GPOS 之外的逐对字距表）读不读。Chromium 112 自带的 HarfBuzz 5.3.1 不应用 Neoneon 的那张
# （probes/kern-probe 在真实运行时里实测：字体开关怎么设，宽度都不变；全部 8836 对可打印 ASCII 相邻都没有字距），
# 所以缺省把这张表从整形器手里拿走。``--legacy-kern`` 打开后按新版 HarfBuzz 的行为应用它，用来对照。
LEGACY_KERN = False


def hb_scale(px: float) -> int:
    """Blink 给 HarfBuzz 定的 16.16 比例（``SkiaScalarToHarfBuzzPosition(size)``）：float32 的字号乘 65536 后向零截断。"""
    return int(np.float32(np.float32(px)) * np.float32(65536))


def without_legacy_kern(data: bytes, index: int) -> bytes:
    """把第 ``index`` 号字面的表目录里 ``kern`` 表的名字改掉，整形器就找不到它。其余字节不动。"""
    buf = bytearray(data)
    base = 0
    if buf[:4] == b"ttcf":
        base = int.from_bytes(buf[12 + 4 * index:16 + 4 * index], "big")
    num_tables = int.from_bytes(buf[base + 4:base + 6], "big")
    for i in range(num_tables):
        rec = base + 12 + 16 * i
        if buf[rec:rec + 4] == b"kern":
            buf[rec:rec + 4] = b"krnX"
    return bytes(buf)


def shape(face: "Face", text: str, px: float) -> list[tuple[int, float, float]]:
    """整形一段。前进宽度按 ``Face.advance`` 给（浏览器在 macOS 上的两条来路，见那边的说明），
    这里只是把 HarfBuzz 接上这条宽度，再取它排出来的字形号与偏移。返回 (字形号, x 前进, x 偏移)，单位像素、float32。"""
    font = hb.Font(face.hb)
    scale = hb_scale(px)
    font.scale = (scale, scale)
    # 换掉整套回调后没设的函数不会回落到默认实现，所以字形查找也由这里给：按 cmap 找，找不到就是 0 号。
    funcs = hb.FontFuncs()
    funcs.set_nominal_glyph_func(lambda _font, unicode, _data: face.gids.get(unicode, 0), None)
    funcs.set_glyph_h_advance_func(lambda _font, glyph, _data: face.advance(glyph, px), None)
    font.funcs = funcs
    buf = hb.Buffer()
    buf.add_str(text)
    buf.guess_segment_properties()
    hb.shape(font, buf)
    f32 = np.float32
    return [(info.codepoint, f32(pos.x_advance / 65536), f32(pos.x_offset / 65536))
            for info, pos in zip(buf.glyph_infos, buf.glyph_positions)]


def parse_font(font_str: str) -> tuple[bool, bool, float, list[str]]:
    """拆 CSS font 字符串：是否粗体、是否斜体、字号、字体族列表。"""
    bold = font_str.startswith("bold ")
    rest = font_str[5:] if bold else font_str
    italic = rest.startswith("italic ")
    rest = rest[7:] if italic else rest
    size = 0.0
    m = re.match(r"(\d+(?:\.\d+)?)px ", rest)
    if m:
        size = effective_size(m.group(1), SIZE_MODE)
        rest = rest[m.end():]
    return bold, italic, size, [f.strip() for f in rest.split(",")]


class BoundsPen(BasePen):
    """算两种框：``tight`` 是曲线的真实极值，``control`` 把控制点也算进去。单位是字体单位。"""

    def __init__(self, glyph_set=None):
        super().__init__(glyph_set)
        self.tight: list[float] | None = None
        self.control: list[float] | None = None

    @staticmethod
    def _add(box, x, y):
        return [x, y, x, y] if box is None else [min(box[0], x), min(box[1], y), max(box[2], x), max(box[3], y)]

    def _moveTo(self, pt):
        self.tight = self._add(self.tight, *pt)
        self.control = self._add(self.control, *pt)

    def _lineTo(self, pt):
        self._moveTo(pt)

    def _qCurveToOne(self, p1, p2):
        p0 = self._getCurrentPoint()
        dx, dy = p0[0] - 2 * p1[0] + p2[0], p0[1] - 2 * p1[1] + p2[1]
        denom = dx * dx + dy * dy
        if denom:
            t = ((p0[0] - p1[0]) * dx + (p0[1] - p1[1]) * dy) / denom
            if 0 < t < 1:
                u = 1 - t
                self.tight = self._add(self.tight, u * u * p0[0] + 2 * u * t * p1[0] + t * t * p2[0],
                                       u * u * p0[1] + 2 * u * t * p1[1] + t * t * p2[1])
        self.tight = self._add(self.tight, *p2)
        self.control = self._add(self._add(self.control, *p1), *p2)

    def _curveToOne(self, p1, p2, p3):
        p0 = self._getCurrentPoint()
        for axis in (0, 1):
            a = -p0[axis] + 3 * p1[axis] - 3 * p2[axis] + p3[axis]
            b = 2 * (p0[axis] - 2 * p1[axis] + p2[axis])
            c = p1[axis] - p0[axis]
            roots = []
            if abs(a) < 1e-12:
                if abs(b) > 1e-12:
                    roots.append(-c / b)
            else:
                disc = b * b - 4 * a * c
                if disc >= 0:
                    sq = math.sqrt(disc)
                    roots += [(-b + sq) / (2 * a), (-b - sq) / (2 * a)]
            for t in roots:
                if 0 < t < 1:
                    u = 1 - t
                    x = u ** 3 * p0[0] + 3 * u * u * t * p1[0] + 3 * u * t * t * p2[0] + t ** 3 * p3[0]
                    y = u ** 3 * p0[1] + 3 * u * u * t * p1[1] + 3 * u * t * t * p2[1] + t ** 3 * p3[1]
                    self.tight = self._add(self.tight, x, y)
        self.tight = self._add(self.tight, *p3)
        self.control = self._add(self._add(self._add(self.control, *p1), *p2), *p3)

    def _closePath(self):
        pass

    def _endPath(self):
        pass


class Face:
    """一个字面：HarfBuzz 拿来整形，fontTools 拿来取轮廓，Skia 拿来按浏览器的做法取路径。"""

    def __init__(self, path: Path, index: int):
        data = path.read_bytes()
        self.name = f"{path.name}#{index}"
        self.path = path
        self.index = index
        if LEGACY_KERN:
            self.hb = hb.Face(data, index)
        else:
            self.hb = hb.Face(without_legacy_kern(data, index), index)
        self.upem = self.hb.upem
        # 按路径打开而不是按字节：fontTools 只有从真实文件读入的字库才能再拆成单字体文件存出去。
        self.tt = TTFont(str(path), fontNumber=index, lazy=True)
        self.cmap = self.tt.getBestCmap()
        self.order = self.tt.getGlyphOrder()
        self.glyphs = self.tt.getGlyphSet()
        # hmtx 里的原始前进宽度（字体单位），按字形号取。
        metrics = self.tt["hmtx"].metrics
        self.units = [metrics[name][0] for name in self.order]
        # 码位 → 字形号。
        positions = {name: i for i, name in enumerate(self.order)}
        self.gids = {cp: positions[name] for cp, name in self.cmap.items()}
        # Blink 在 macOS 上按字体有没有 trak 表（且没有 sbix 表）决定前进宽度从哪条来路拿，见 advance()。
        self.trak_path = "trak" in self.tt and "sbix" not in self.tt
        self._cache: dict[int, tuple] = {}
        self._typeface = None
        self._sk_fonts: dict[tuple, object] = {}

    def has(self, ch: str) -> bool:
        return ord(ch) in self.cmap

    def advance(self, gid: int, px: float) -> int:
        """单个字形的 16.16 前进宽度，与 Chromium 112 在 macOS 上交给 HarfBuzz 的值逐位相同。

        Blink 的 ``harfbuzz_face.cc`` 按字体分两条来路（``tools/advance-fit.py`` 在真实运行时里逐字形核对过）：

        - 字体有 ``trak`` 表、没有 ``sbix`` 表（PingFang SC）：用 HarfBuzz 自己的 hmtx 宽度，子字体向父字体
          换算时按 int64 整除、向零截断：``units × scale / upem``。
        - 其余字体（四个内置字体、Menlo）：用 Skia 也就是 CoreText 的浮点宽度，float32 乘 65536 后向零截断。
          合成粗体不改变前进宽度。

        ``scale`` 是 ``hb_scale(px)``。两条来路都截断，所以比「四舍五入的缩放」小 1 个单位是常态。
        """
        units = self.units[gid]
        if self.trak_path:
            return units * hb_scale(px) // self.upem
        f32 = np.float32
        width = f32(np.float64(units) * np.float64(f32(px)) / np.float64(self.upem))
        return int(f32(width * f32(65536)))

    def bounds(self, gid: int) -> tuple:
        """三种框，都是 (xmin, ymin, xmax, ymax)；没有轮廓的字形三项都是 None。"""
        if gid not in self._cache:
            glyph_name = self.order[gid]
            pen = BoundsPen(self.glyphs)
            self.glyphs[glyph_name].draw(pen)
            if pen.tight is None:
                header = None
            elif "glyf" in self.tt:
                g = self.tt["glyf"][glyph_name]
                header = [g.xMin, g.yMin, g.xMax, g.yMax]
            else:
                cs = self.tt["CFF "].cff[0].CharStrings
                header = list(cs[glyph_name].calcBounds(cs))
            self._cache[gid] = (pen.tight, pen.control, header)
        return self._cache[gid]

    def sk_font(self, px: float, embolden: bool, italic: bool):
        """Skia 的字体对象，设置与 Blink 在 macOS 上给 Skia 的一致：抗锯齿、不提示、亚像素定位、
        合成粗体用描边、合成斜体错切 -1/4。"""
        key = (px, embolden, italic)
        if key not in self._sk_fonts:
            if self._typeface is None:
                self._typeface = skia.Typeface.MakeFromFile(str(self.path), self.index)
                if self._typeface is None and self.index:
                    # skia-python 读不了字体集合里非 0 号的字面，会返回空并退回系统默认字体。
                    # 用 fontTools 把这一号字面拆成单字体文件再读，轮廓与字形号都不变。
                    with tempfile.TemporaryDirectory() as scratch:
                        single = Path(scratch) / "face.ttf"
                        self.tt.save(str(single))
                        self._typeface = skia.Typeface.MakeFromFile(str(single))
                if self._typeface is None:
                    raise SystemExit(f"Skia 读不了字体 {self.name}")
            font = skia.Font(self._typeface, px)
            font.setSubpixel(True)
            font.setHinting(skia.FontHinting.kNone)
            font.setEdging(skia.Font.Edging.kAntiAlias)
            font.setEmbolden(embolden)
            font.setSkewX(SYNTHETIC_ITALIC_SKEW if italic else 0)
            self._sk_fonts[key] = [font, {}]
        return self._sk_fonts[key]

    def sk_bounds(self, sk_font, gid: int):
        """Blink 在 macOS 上取字形框的做法：``font.getPath()`` 之后取 ``path.getBounds()``。
        返回 (left, top, right, bottom)，单位像素、基线相对、y 向下；没有路径或框为空时返回 None。"""
        font, cache = sk_font
        if gid not in cache:
            path = font.getPath(gid)
            b = path.getBounds() if path is not None else None
            cache[gid] = None if b is None or b.isEmpty() else (b.left(), b.top(), b.right(), b.bottom())
        return cache[gid]


def script_of(ch: str) -> str | None:
    """字符的文字系统，只区分语料里会出现的几类；数字、空白、标点这类通用与继承的字符返回 None。"""
    o = ord(ch)
    if 0x4E00 <= o <= 0x9FFF or 0x3400 <= o <= 0x4DBF or 0x3040 <= o <= 0x30FF or 0xF900 <= o <= 0xFAFF or 0xFF66 <= o <= 0xFF9D:
        return "HAN"
    if 0x0370 <= o <= 0x03FF or 0x1F00 <= o <= 0x1FFF:
        return "GREK"
    if 0x0400 <= o <= 0x04FF:
        return "CYRL"
    if 0x0041 <= o <= 0x005A or 0x0061 <= o <= 0x007A or 0x00C0 <= o <= 0x024F or 0x1E00 <= o <= 0x1EFF:
        return "LATN"
    return None


def scripts_of(text: str) -> list[str]:
    """浏览器按文字系统切分整形段。通用与继承的字符没有自己的文字系统，并入前面那一段；
    开头就是通用字符时并入后面那一段。"""
    scripts = [script_of(ch) for ch in text]
    resolved = list(scripts)
    last = None
    for i, s in enumerate(scripts):
        if s is None:
            resolved[i] = last if last is not None else next((t for t in scripts[i:] if t is not None), "")
        else:
            last = s
    return resolved


f32 = np.float32
WORD_DELIMITERS = " \t"

# Blink 的 Character::IsCJKIdeographOrSymbol（character_property_data.h）：判断按词切分时哪些字算「CJK 字或符号」。
CJK_SYMBOL_CHARS = frozenset([
    0x2C7, 0x2CA, 0x2CB, 0x2D9, 0x2020, 0x2021, 0x2030, 0x203B, 0x203C, 0x2042, 0x2047, 0x2048, 0x2049, 0x2051, 0x20DD, 0x20DE,
    0x2100, 0x2103, 0x2105, 0x2109, 0x210A, 0x2113, 0x2116, 0x2121, 0x212B, 0x213B, 0x2150, 0x2151, 0x2152, 0x217F, 0x2189,
    0x2307, 0x23F0, 0x23F3, 0x2312, 0x23CE, 0x2423, 0x25A0, 0x25A1, 0x25A2, 0x25AA, 0x25AB, 0x25B1, 0x25B2, 0x25B3, 0x25B6,
    0x25B7, 0x25BC, 0x25BD, 0x25C0, 0x25C1, 0x25C6, 0x25C7, 0x25C9, 0x25CB, 0x25CC, 0x25EF, 0x2605, 0x2606, 0x260E, 0x2616,
    0x2617, 0x261D, 0x2640, 0x2642, 0x267F, 0x2693, 0x26A0, 0x26A1, 0x26BD, 0x26BE, 0x26CE, 0x26D4, 0x26EA, 0x26F5, 0x26F9,
    0x26FA, 0x26FD, 0x2705, 0x2708, 0x2713, 0x271A, 0x2728, 0x273F, 0x2740, 0x274C, 0x274E, 0x27B0, 0x27BF, 0x2B1A, 0x2B1B,
    0x2B1C, 0x2B50, 0x2B55, 0xFE10, 0xFE11, 0xFE12, 0xFE19, 0xFF1D, 0x1F100, 0x1F004, 0x1F0CF, 0x1F18E])
CJK_SYMBOL_RANGES = [
    (0x2695, 0x2696), (0x2E80, 0x2FDF), (0x31C0, 0x31EF), (0x3400, 0x4DBF), (0x4E00, 0x9FFF), (0xF900, 0xFAFF),
    (0x20000, 0x2FFFF), (0x2156, 0x215A), (0x2160, 0x216B), (0x2170, 0x217B), (0x231A, 0x231B), (0x23E9, 0x23EC),
    (0x23BE, 0x23CC), (0x2460, 0x2492), (0x249C, 0x24FF), (0x25CE, 0x25D3), (0x25E2, 0x25E6), (0x25FD, 0x25FE),
    (0x2600, 0x2603), (0x2660, 0x266F), (0x2614, 0x2615), (0x2648, 0x2653), (0x26AA, 0x26AB), (0x26C4, 0x26C5),
    (0x26F2, 0x26F3), (0x2753, 0x2757), (0x2763, 0x2764), (0x2672, 0x267D), (0x2776, 0x277F), (0x2795, 0x2797),
    (0x270A, 0x270D), (0x2FF0, 0x302D), (0x3031, 0x312F), (0x3190, 0x31BF), (0x3200, 0x33FF), (0x4DC0, 0x4DFF),
    (0xF860, 0xF862), (0xFE30, 0xFE6F), (0xFF00, 0xFF0C), (0xFF0E, 0xFF1A), (0xFF1F, 0xFFEF), (0x16FE0, 0x16FFF),
    (0x17000, 0x187FF), (0x18800, 0x18AFF), (0x1B000, 0x1B0FF), (0x1B100, 0x1B12F), (0x1B170, 0x1B2FF), (0x1F110, 0x1F129),
    (0x1F130, 0x1F149), (0x1F150, 0x1F169), (0x1F170, 0x1F189), (0x1F191, 0x1F19A), (0x1F1E6, 0x1F1FF), (0x1F200, 0x1F6FF),
    (0x1F3FB, 0x1F3FF), (0x1F6DC, 0x1F6DF), (0x1F7E0, 0x1F7EB), (0x1F7F0, 0x1F7F0), (0x1F900, 0x1F90F), (0x1F910, 0x1F918),
    (0x1F919, 0x1F97F), (0x1F980, 0x1F9BF), (0x1F9C0, 0x1F9FF), (0x1FA70, 0x1FA7C), (0x1FA80, 0x1FA88), (0x1FA90, 0x1FABD),
    (0x1FABF, 0x1FAC5), (0x1FACE, 0x1FACF), (0x1FAD0, 0x1FADB), (0x1FAE0, 0x1FAE8), (0x1FAF0, 0x1FAF8)]
# Unicode 15 的 emoji-data.txt 里 Emoji_Component 与 Extended_Pictographic 两个属性（ICU 72 用的就是它）。
EMOJI_COMPONENT_RANGES = [(0x23, 0x23), (0x2A, 0x2A), (0x30, 0x39), (0x200D, 0x200D), (0x20E3, 0x20E3), (0xFE0F, 0xFE0F),
                          (0x1F1E6, 0x1F1FF), (0x1F3FB, 0x1F3FF), (0x1F9B0, 0x1F9B3), (0xE0020, 0xE007F)]
EXTENDED_PICTOGRAPHIC_RANGES = [
    (0x00A9, 0x00A9), (0x00AE, 0x00AE), (0x203C, 0x203C), (0x2049, 0x2049), (0x2122, 0x2122), (0x2139, 0x2139),
    (0x2194, 0x2199), (0x21A9, 0x21AA), (0x231A, 0x231B), (0x2328, 0x2328), (0x2388, 0x2388), (0x23CF, 0x23CF),
    (0x23E9, 0x23F3), (0x23F8, 0x23FA), (0x24C2, 0x24C2), (0x25AA, 0x25AB), (0x25B6, 0x25B6), (0x25C0, 0x25C0),
    (0x25FB, 0x25FE), (0x2600, 0x2605), (0x2607, 0x2612), (0x2614, 0x2685), (0x2690, 0x2705), (0x2708, 0x2712),
    (0x2714, 0x2714), (0x2716, 0x2716), (0x271D, 0x271D), (0x2721, 0x2721), (0x2728, 0x2728), (0x2733, 0x2734),
    (0x2744, 0x2744), (0x2747, 0x2747), (0x274C, 0x274C), (0x274E, 0x274E), (0x2753, 0x2755), (0x2757, 0x2757),
    (0x2763, 0x2764), (0x2795, 0x2797), (0x27A1, 0x27A1), (0x27B0, 0x27B0), (0x27BF, 0x27BF), (0x2934, 0x2935),
    (0x2B05, 0x2B07), (0x2B1B, 0x2B1C), (0x2B50, 0x2B50), (0x2B55, 0x2B55), (0x3030, 0x3030), (0x303D, 0x303D),
    (0x3297, 0x3297), (0x3299, 0x3299), (0x1F000, 0x1F0FF), (0x1F10D, 0x1F10F), (0x1F12F, 0x1F12F), (0x1F16C, 0x1F171),
    (0x1F17E, 0x1F17F), (0x1F18E, 0x1F18E), (0x1F191, 0x1F19A), (0x1F1AD, 0x1F1E5), (0x1F201, 0x1F20F),
    (0x1F21A, 0x1F21A), (0x1F22F, 0x1F22F), (0x1F232, 0x1F23A), (0x1F23C, 0x1F23F), (0x1F249, 0x1F3FA),
    (0x1F400, 0x1F53D), (0x1F546, 0x1F64F), (0x1F680, 0x1F6FF), (0x1F774, 0x1F77F), (0x1F7D5, 0x1F7FF),
    (0x1F80C, 0x1F80F), (0x1F848, 0x1F84F), (0x1F85A, 0x1F85F), (0x1F888, 0x1F88F), (0x1F8AE, 0x1F8FF),
    (0x1F90C, 0x1F93A), (0x1F93C, 0x1F945), (0x1F947, 0x1FAFF), (0x1FC00, 0x1FFFD)]


def in_ranges(cp: int, ranges) -> bool:
    return any(lo <= cp <= hi for lo, hi in ranges)


def is_cjk_symbol(cp: int) -> bool:
    return cp >= 0x2C7 and (cp in CJK_SYMBOL_CHARS or in_ranges(cp, CJK_SYMBOL_RANGES))


def script_of_codepoint(cp: int) -> bytes:
    buf = hb.Buffer()
    buf.add_str(chr(cp))
    buf.guess_segment_properties()
    return buf.script


def is_common_or_inherited(cp: int) -> bool:
    """这个码位是不是「通用」或「继承」文字系统（Blink 用 ICU 的 ``uscript_getScript`` 判断）。
    uharfbuzz 在这两类字符上报 ``None``，没有语言归属的字符也一样。"""
    return script_of_codepoint(cp) in (None, b"Zyyy", b"Zinh")


def word_end(text: str, start: int, is_8bit: bool) -> int:
    """Blink ``CachingWordShapeIterator::NextWordEndIndex``：从 ``start`` 起的这个词到哪结束（不含）。

    空格与制表符是分隔符。整段都是 Latin-1 字符（8 位串）时，词在下一个分隔符前结束，分隔符自己成一个词；
    含有更高码位的字符时，非 CJK 的词还在 CJK 字或符号前结束，CJK 的词每个字一个词（emoji 与修饰符不拆开）。
    只按码位走，没按 UTF-16 码元；语料里没有增补平面字符。
    """
    n = len(text)
    if start + 1 == n or text[start] in WORD_DELIMITERS:
        return start + 1
    if is_8bit:
        end = start + 1
        while end < n and text[end] not in WORD_DELIMITERS:
            end += 1
        return end
    first = ord(text[start])
    if not is_cjk_symbol(first):
        end = start
        while end < n:
            cp = ord(text[end])
            if text[end] in WORD_DELIMITERS or (is_cjk_symbol(cp) and not is_mark_or_modifier(cp)):
                return end
            end += 1
        return n
    has_any_script = not is_common_or_inherited(first)
    end = start + 1
    while end < n:
        cp = ord(text[end])
        if is_mark_or_modifier(cp) or cp == 0x200D or in_ranges(cp, EMOJI_COMPONENT_RANGES) or in_ranges(cp, EXTENDED_PICTOGRAPHIC_RANGES):
            end += 1
            continue
        if is_cjk_symbol(cp):
            if is_common_or_inherited(cp):
                end += 1
                continue
            if not has_any_script:
                has_any_script = True
                end += 1
                continue
        return end
    return n


def is_mark_or_modifier(cp: int) -> bool:
    """``U_GET_GC_MASK(c) & (M | LM | SK)``：组合标记、修饰字母、修饰符号。"""
    return unicodedata.category(chr(cp)) in ("Mn", "Mc", "Me", "Lm", "Sk")


def word_ranges(text: str) -> list[tuple[int, int]]:
    """把一段文字按 Blink 的规则切成词，返回每词的 [起, 止)。"""
    is_8bit = all(ord(c) < 256 for c in text)
    out, start = [], 0
    while start < len(text):
        end = word_end(text, start, is_8bit)
        out.append((start, end))
        start = end
    return out


ZERO_WIDTH = "\u200b"


def normalize_space(text: str) -> str:
    """canvas 测量前对字符的归一（probes/measure-probe 的黄金表实测，逐位相同）：
    制表符、换行类控制字符（U+0009–U+000D）与不换行空格（U+00A0）都按普通空格量，取当前字体的 U+0020 字形；
    软连字符、零宽空格、方向控制符、零宽不换行空格、对象替换符都归一成 U+200B，宽度为 0、没有墨迹。"""
    out = []
    for ch in text:
        cp = ord(ch)
        if cp == 0x09 or 0x0A <= cp <= 0x0D or cp == 0xA0:
            out.append(" ")
        elif cp in (0x00AD, 0x200B, 0xFEFF, 0xFFFC) or 0x200E <= cp <= 0x200F or 0x202A <= cp <= 0x202E:
            out.append(ZERO_WIDTH)
        else:
            out.append(ch)
    return "".join(out)


class RectF:
    """``gfx::RectF``：按 x、y、宽、高存，右沿和下沿每次现算，都是 float32。墨迹框照它的 ``Union`` 合并。"""

    def __init__(self, x=0.0, y=0.0, w=0.0, h=0.0):
        self.x, self.y, self.w, self.h = f32(x), f32(y), f32(w), f32(h)

    def is_empty(self) -> bool:
        return self.w <= 0 or self.h <= 0

    def right(self):
        return f32(self.x + self.w)

    def bottom(self):
        return f32(self.y + self.h)

    def offset(self, dx, dy) -> None:
        self.x, self.y = f32(self.x + dx), f32(self.y + dy)

    def union(self, other: "RectF") -> None:
        if self.is_empty():
            self.x, self.y, self.w, self.h = other.x, other.y, other.w, other.h
        elif not other.is_empty():
            rx, ry = f32(min(self.x, other.x)), f32(min(self.y, other.y))
            rr, rb = max(self.right(), other.right()), max(self.bottom(), other.bottom())
            self.x, self.y, self.w, self.h = rx, ry, f32(rr - rx), f32(rb - ry)


def outline_box(box, upem: int, px: float, synthetic: bool, italic: bool, embolden: str):
    """字体单位的外框换成像素（基线相对、y 向下）。合成粗体按平直边缘外扩，合成斜体按错切变换两端。"""
    s = px / upem
    left, top, right, bottom = f32(box[0] * s), f32(-box[3] * s), f32(box[2] * s), f32(-box[1] * s)
    if synthetic and embolden == "skia":
        e = f32(fake_bold_outset(px))
        left, top, right, bottom = f32(left - e), f32(top - e), f32(right + e), f32(bottom + e)
    if italic:
        k = SYNTHETIC_ITALIC_SKEW
        left, right = min(f32(left + k * top), f32(left + k * bottom)), max(f32(right + k * top), f32(right + k * bottom))
    return left, top, right, bottom


class Model:
    def __init__(self, bounds: str, embolden: str = "none"):
        self.kind = BOUNDS.index(bounds)
        self.embolden = embolden
        self._faces: dict[tuple, Face] = {}
        self._system: dict[str, Face] = {}

    def family_face(self, family: str, bold: bool) -> tuple[Face, bool]:
        """按 CSS 字重匹配选字面；返回 (字面, 是否合成粗体)。"""
        wanted = 700 if bold else 400
        if family not in self._faces:
            path, weights = FAMILIES[family]
            self._faces[family] = {w: (Face(system_font(path) if isinstance(path, str) else path, i), w)
                                   for w, i in weights.items()}
        faces = self._faces[family]
        if wanted in faces:
            pick = wanted
        elif wanted > 500:
            pick = min((w for w in faces if w > wanted), default=max(faces))
        else:
            pick = max((w for w in faces if w < wanted), default=min(faces))
        face, weight = faces[pick]
        return face, bold and weight < BOLD_WEIGHT

    def system_face(self, name: str, bold: bool, italic: bool) -> Face:
        key = (name, bold, italic)
        if key not in self._system:
            self._system[key] = Face(system_font(name), FALLBACK_FACES.get(name, {}).get((bold, italic), 0))
        return self._system[key]

    def pick_face(self, ch: str, candidates: list, style: tuple, fallback: list[str]) -> tuple:
        """这个字由哪个字面出：按字体族列表逐个找；都没有时查登记的系统回退字体，按 (粗体, 斜体) 取它的字面。
        返回 (字面, 是否合成粗体, 是否错切)。回退字体取到的都是真字面，不再合成。"""
        for face, synthetic in candidates:
            if face.has(ch):
                return face, synthetic, style[1]
        if ch not in FALLBACK:
            raise UnknownFallback(ch)
        fallback.append(ch)
        return self.system_face(FALLBACK[ch], *style), False, False

    def split_runs(self, word: str, candidates: list, style: tuple, fallback: list[str]) -> list[tuple]:
        """一个词里按「字面 + 文字系统 + 合成方式」切成整形段（浏览器按字体回退与文字系统切分段）。"""
        runs: list[list] = []
        for ch, script in zip(word, scripts_of(word)):
            if ch == ZERO_WIDTH:
                continue
            face, synthetic, skew = self.pick_face(ch, candidates, style, fallback)
            if runs and runs[-1][0] is face and runs[-1][4] == script and runs[-1][2] == synthetic and runs[-1][3] == skew:
                runs[-1][1].append(ch)
            else:
                runs.append([face, [ch], synthetic, skew, script])
        return [(face, "".join(chars), synthetic, skew) for face, chars, synthetic, skew, _ in runs]

    def glyph_box(self, face: "Face", sk_font, gid: int, synthetic: bool, italic: bool, px: float):
        if self.kind == BOUNDS.index("skia"):
            return face.sk_bounds(sk_font, gid)
        box = face.bounds(gid)[self.kind]
        return None if box is None else outline_box(box, face.upem, px, synthetic, italic, self.embolden)

    def measure(self, font_str: str, text: str) -> dict:
        """对齐 canvas ``measureText`` 的 width 与墨迹框，累加的层级和每一步的 float32 都照 Blink：

        字形宽度按运行（同字面、同文字系统的一段）逐个相加；运行宽度与运行墨迹框（起点是前面各运行宽度之和）
        合成一个词；各词宽度相加、墨迹框平移后合并成整段。见 ``ShapeResult::ComputeGlyphPositions``、
        ``ShapeResult::ComputeInkBounds``、``CachingWordShaper::Width``、``TextMetrics::Update``。
        """
        bold, italic, px, families = parse_font(font_str)
        candidates = [self.family_face(f, bold) for f in families]
        fallback: list[str] = []
        bounds = RectF()
        width = f32(0)
        for start, end in word_ranges(text):
            word = normalize_space(text[start:end])
            word_width, word_bounds = f32(0), RectF()
            for face, chars, synthetic, skew in self.split_runs(word, candidates, (bold, italic), fallback):
                sk_font = face.sk_font(px, synthetic and self.embolden == "skia", skew) if skia is not None else None
                origin, run_width, run_bounds = word_width, f32(0), RectF()
                for gid, adv, x_offset in shape(face, chars, px):
                    box = self.glyph_box(face, sk_font, gid, synthetic, skew, px)
                    if box is not None:
                        glyph = RectF(box[0], box[1], f32(box[2] - box[0]), f32(box[3] - box[1]))
                        glyph.offset(x_offset, 0)
                        glyph.offset(origin, 0)
                        run_bounds.union(glyph)
                    origin = f32(origin + adv)
                    run_width = f32(run_width + adv)
                word_bounds.union(run_bounds)
                word_width = f32(word_width + run_width)
            word_bounds.offset(width, 0)
            bounds.union(word_bounds)
            width = f32(width + word_width)
        # 交出去的值转成 Python 的双精度：遗留代码把这几个量相加、取整时用的是 JS 的双精度。
        return {"width": float(width), "left": float(f32(-bounds.x)), "right": float(bounds.right()),
                "asc": float(f32(-bounds.y)), "desc": float(bounds.bottom()), "fallback": fallback}


def round2(v: float) -> float:
    """遗留的 ``roundDecimalPlaces(v, 2)``：乘 100、四舍五入、再除回去。"""
    return js_round(v * 100) / 100


def js_round(v: float) -> float:
    """JS 的 ``Math.round``：向正无穷方向取整，所以 -0.5 得 -0、-1.5 得 -1。"""
    return math.floor(v + 0.5)


def first_bg_height(geo: dict, options: dict) -> float:
    """``clacBgImgSize()`` 第一次估出的背景高，也就是 ``genTextImg()`` 拿到的 ``bgHeight``。

    遗留的签名是 ``clacBgImgSize(height = this.sizeInfo.h)``，无参调用时 ``height`` 是真值，
    所以走的是「指定高度」分支：重置高度直接取原图高，不与重置后的高度比较。
    """
    w, h = geo["input"]["orientedWidth"], geo["input"]["orientedHeight"]
    reset_w, reset_h = geo["reset"]["resetW"], geo["reset"]["resetH"]
    rate = reset_w / reset_h
    reset_h = h
    reset_w = math.ceil(reset_h * rate)
    main_rate = (options.get("main_img_w_rate") or 90) / 100
    if w / reset_w > main_rate:
        reset_w = math.ceil(w / main_rate)
        reset_h = math.ceil(reset_w / rate)
    return reset_h


CSS_UNITS = {"px": 1.0, "pt": 96 / 72, "pc": 16.0, "in": 96.0, "cm": 96 / 2.54, "mm": 96 / 25.4, "q": 96 / 101.6}


def css_px(value: str) -> float:
    """SVG 根元素上的长度换成 CSS 像素（``<img>`` 的自然尺寸就是这么算的）：不带单位是像素，
    带单位按 96 dpi 换算；百分比换算不了，返回 None。"""
    m = re.fullmatch(r"\s*(-?[\d.]+(?:e-?\d+)?)\s*([a-z%]*)\s*", value)
    if not m or m.group(2) == "%":
        return None
    return float(m.group(1)) * CSS_UNITS.get(m.group(2), 1.0)


def svg_ratio(src: str) -> float | None:
    """图标段的固有宽高比。遗留用的是 ``<img>`` 的自然尺寸，这里读 SVG 根元素的 width/height。"""
    if not src.startswith("file://"):
        return None
    path = Path(src[7:])
    if not path.exists():
        return None
    head = path.read_text(errors="replace")[:2000]
    tag = re.search(r"<svg\b[^>]*>", head)
    if not tag:
        return None
    w = re.search(r'\bwidth="([^"]+)"', tag.group(0))
    h = re.search(r'\bheight="([^"]+)"', tag.group(0))
    if w and h and css_px(h.group(1)):
        # ``<img>`` 的自然宽高是取整后的整数（224pt = 298.67px 变成 299），JS 拿到的是整数再相除。
        return round(js_round(css_px(w.group(1)))) / round(js_round(css_px(h.group(1))))
    view = re.search(r'viewBox="[\d.\-]+[ ,]+[\d.\-]+[ ,]+([\d.]+)[ ,]+([\d.]+)"', tag.group(0))
    return float(view.group(1)) / float(view.group(2)) if view and float(view.group(2)) else None


def predict_layer(model: Model, segs: list[dict], template: dict, options: dict, bg_h: float, margin: float,
                  vertical: str) -> list[dict]:
    """复现 ``createTextImg``：给定保留下来的各项、所属模板与选项，算出每段的 x、y、w、h 与画布高。

    转储里只有保留下来的段的字体串，模板自身的字体参数（字号、粗体、斜体、族）要从配置里取：
    样例文本用的是「模板字体参数与各槽位字体参数里最大的字号、任一为粗则粗」，族取模板的。
    模板字号是 ``bgHeight * size / 100``（不取整），字段字号是 ``round(bgHeight * size / 100)``。
    """
    text = [s for s in segs if s["type"] == "text"]
    if not segs:
        return None
    t_font = template.get("font") or {}
    def_family = t_font.get("font") or options.get("font") or "PingFang SC"
    def_bold, def_italic = bool(t_font.get("bold")), bool(t_font.get("italic"))
    def_size = bg_h * (t_font.get("size") or 0) / 100
    parsed = [parse_font(s["font"]) for s in text]
    max_size = max([def_size, *[p[2] for p in parsed]])
    any_bold = def_bold or any(p[0] for p in parsed)
    sample_font = f"{'bold ' if any_bold else ''}{'italic ' if def_italic else ''}{max_size}px {def_family}, PingFang SC"
    sample = SAMPLE_WITH_IMG if any(s["type"] == "img" for s in segs) else "".join(s["value"] for s in text)
    info = model.measure(sample_font, sample)
    baseline = math.ceil(info["asc"])
    canvas_h = template.get("height") or math.ceil(max(info["asc"] + info["desc"] + 2 * margin, max_size))

    out = []
    x = 30.0
    for s in segs:
        info = model.measure(s["font"], s["value"] if s["type"] == "text" else SAMPLE_ICON)
        if s["type"] == "img":
            h = math.ceil(info["asc"])
            ratio = svg_ratio(s.get("src", ""))
            w = math.ceil(h * ratio) if ratio else s["w"]
            y = round2((canvas_h - h) / 2) if vertical == "center" else \
                round2(baseline - h + h * 0.03 + (canvas_h - baseline) / 2)
        else:
            h = math.ceil(info["asc"] + info["desc"])
            w = max(math.ceil(info["left"] + info["right"]), info["width"])
            y = round2(h + (canvas_h - h) / 2) if vertical == "center" else round2(baseline + (canvas_h - baseline) / 2)
        out.append({"x": x, "y": y, "w": w, "h": h, "width": info["width"]})
        x += w
    return {"canvas_h": canvas_h, "baseline": baseline, "segs": out, "sample": sample_font}


def close(a: float, b: float) -> bool:
    return abs(a - b) <= TOL


class UnknownFallback(KeyError):
    """两个字面里都没有、又没登记系统回退字体的字符。继承 KeyError 是为了让调用处照旧拿到那个字符。"""


MEASURE_FIELDS = (("width", "width"), ("left", "left"), ("right", "right"), ("asc", "ascent"), ("desc", "descent"))


def compare_measured(model: Model, pairs: list[dict], golden: list[dict]) -> tuple[Counter, list[dict]]:
    """逐对比较模型与真实运行时的 ``measureText`` 五个量，要求逐位相同（黄金表由 probes/measure-probe 录）。"""
    stats: Counter = Counter()
    bad: list[dict] = []
    for (font, text), g in zip(((p["font"], p["text"]) for p in pairs), golden):
        try:
            m = model.measure(font, text)
        except UnknownFallback as e:
            stats["unknown-fallback"] += 1
            bad.append({"font": font, "text": text, "error": f"没有登记系统回退字符 {e.args[0]!r}"})
            continue
        mismatched = [mine for mine, theirs in MEASURE_FIELDS if float(m[mine]) != float(g[theirs])]
        for mine, theirs in MEASURE_FIELDS:
            stats[mine] += mine not in mismatched
            stats[f"{mine}-maxdiff"] = max(stats[f"{mine}-maxdiff"], abs(float(m[mine]) - float(g[theirs])))
        stats["pairs"] += 1
        stats["all-exact"] += not mismatched
        if mismatched:
            bad.append({"font": font, "text": text, "fields": mismatched,
                        "golden": {theirs: g[theirs] for _, theirs in MEASURE_FIELDS},
                        "model": {mine: float(m[mine]) for mine, _ in MEASURE_FIELDS}})
    return stats, bad


def report_measured(stats: Counter, bad: list[dict], verbose: bool) -> None:
    n = stats["pairs"]
    print(f"measureText 黄金表：{n} 对；五个量全部逐位相同 {stats['all-exact']} 对；"
          + "  ".join(f"{mine} {stats[mine]}/{n}" for mine, _ in MEASURE_FIELDS))
    print("  墨迹框最大绝对差（像素）："
          + "  ".join(f"{mine} {stats[f'{mine}-maxdiff']:.2e}" for mine, _ in MEASURE_FIELDS if mine != "width"))
    if stats["unknown-fallback"]:
        print(f"  模型没有登记系统回退字符的对：{stats['unknown-fallback']}")
    for b in bad[:40 if verbose else 15]:
        if "error" in b:
            print(f"  {b['font'][:40]:40s} {b['text']!r}: {b['error']}")
            continue
        print(f"  {b['font'][:40]:40s} {b['text'][:20]!r}: 不同的量 {b['fields']}")
        for mine, theirs in MEASURE_FIELDS:
            if mine in b["fields"]:
                print(f"      {mine:6s} 黄金 {b['golden'][theirs]!r:22s} 模型 {b['model'][mine]!r}")
    if len(bad) > (40 if verbose else 15):
        print(f"  ……共 {len(bad)} 对不一致")



def main() -> None:
    global SIZE_MODE, LEGACY_KERN
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--golden-root", type=Path, default=REPO / ".work/rust-migration/golden-meta")
    ap.add_argument("--case", help="只跑这一个用例")
    ap.add_argument("--bounds", choices=BOUNDS, default="tight")
    ap.add_argument("--size", choices=SIZE_MODES, default=SIZE_MODE, help="字号的取法")
    ap.add_argument("--embolden", choices=EMBOLDEN_MODES, default="none", help="合成粗体怎么算外扩")
    ap.add_argument("--legacy-kern", action="store_true", help="按新版 HarfBuzz 的行为应用老式 kern 表（对照用）")
    ap.add_argument("--grid", action="store_true", help="把字号取法的每种组合都跑一遍，只打印汇总行")
    ap.add_argument("--json", type=Path, help="把逐段的比较结果写成 JSON")
    ap.add_argument("--dump-inputs", type=Path,
                    help="把模型量过的全部 (字体串, 文本) 对写成 JSON 数组，供真实运行时录 measureText 的黄金表")
    ap.add_argument("--measure-golden", type=Path,
                    help="对照 measureText 的黄金表：给目录时读其中的 inputs.json 与 golden.json"
                         "（或 tasks/T6 下的 measure-inputs.json 与 measure-golden.json）；然后只做这项对照")
    ap.add_argument("--verbose", action="store_true")
    args = ap.parse_args()
    files = sorted(args.golden_root.glob("*/dump/*/geometry.json"))
    if args.case:
        files = [f for f in files if f.parents[2].name == args.case]

    if args.measure_golden:
        SIZE_MODE = "f32-trunc"
        folder = args.measure_golden
        in_name, out_name = ("inputs.json", "golden.json") if (folder / "inputs.json").exists() else ("measure-inputs.json", "measure-golden.json")
        pairs = json.loads((folder / in_name).read_text(encoding="utf-8"))
        golden = json.loads((folder / out_name).read_text(encoding="utf-8"))["out"]
        if len(pairs) != len(golden):
            raise SystemExit(f"输入 {len(pairs)} 对与黄金 {len(golden)} 项条数不一致")
        stats, bad = compare_measured(Model(args.bounds, embolden=args.embolden), pairs, golden)
        report_measured(stats, bad, args.verbose)
        return

    if args.grid:
        model = Model(args.bounds)
        for size in SIZE_MODES:
            SIZE_MODE = size
            s = analyse(model, files)["stats"]
            print(f"字号 {size:13s}  w 逐位相同 {s['w-exact']:4d}/{s['segments']}  w 全等 {s['w-ok']:4d}  "
                  f"h 全等 {s['h-ok']:4d}  画布高 {s['canvas-ok']}/{s['layers']}  y 都不对的图层 {s['y-both-miss']}")
        return

    SIZE_MODE, LEGACY_KERN = args.size, args.legacy_kern
    model = Model(args.bounds, embolden=args.embolden)
    if args.dump_inputs:
        seen: dict[tuple[str, str], None] = {}
        original = model.measure

        def recording(font_str: str, text: str) -> dict:
            seen[(font_str, text)] = None
            return original(font_str, text)

        model.measure = recording  # type: ignore[method-assign]
    report(analyse(model, files), args)
    if args.dump_inputs:
        args.dump_inputs.parent.mkdir(parents=True, exist_ok=True)
        pairs = [{"font": font, "text": text} for font, text in sorted(seen)]
        args.dump_inputs.write_text(json.dumps(pairs, ensure_ascii=False, indent=0) + "\n", encoding="utf-8")
        print(f"模型量过的 (字体串, 文本) 对共 {len(pairs)} 个，写到 {args.dump_inputs}")


def analyse(model: Model, files: list[Path]) -> dict:
    stats = Counter()
    by_font: dict[str, Counter] = {}
    fallback_chars: Counter = Counter()
    problems: list[dict] = []
    details: list[dict] = []
    templates_with_height = set()
    vertical_counts: Counter = Counter()

    for f in files:
        case = f.parents[2].name
        fixture = f.parents[0].name
        geo = json.loads(f.read_text())
        cfg = json.loads((f.parents[2] / "effective-config.json").read_text())
        options = cfg["options"]
        for t in cfg["temps"]:
            if t.get("height"):
                templates_with_height.add(f"{case}/{t['key']}")
        if not geo.get("texts"):
            continue
        bg_h = first_bg_height(geo, options)
        margin = bg_h * (options.get("text_margin") or 0) / 100
        # 图层与启用且模板非空的配置模板一一对应（遗留按模板顺序逐个生成）。
        used = [t for t in cfg["temps"] if t.get("use") and str(t.get("temp") or "").strip()]
        if len(used) != len(geo["texts"]):
            stats["layer-template-mismatch"] += 1
        for li, layer in enumerate(geo["texts"]):
            segs = layer["segments"]
            layer_h = layer["h"] - (bg_h * 0.027 if li == len(geo["texts"]) - 1 else 0)
            # 图层与启用且模板非空的配置模板一一对应（遗留按模板顺序逐个生成）。对不上时
            # （有的模板因为没有有效槽位被跳过），逐个模板试，取 y 能对上的那个。
            in_order = len(used) == len(geo["texts"]) and li < len(used)
            templates = [used[li]] if in_order else used
            attempts = [(t, v) for t in templates
                        for v in dict.fromkeys((t.get("verticalAlign") or "baseline", "baseline", "center"))]
            pred = None
            matched = False
            for cand, vertical in attempts:
                try:
                    pred = predict_layer(model, segs, cand, options, bg_h, margin, vertical)
                except UnknownFallback as e:
                    fallback_chars[str(e.args[0])] += 1
                    stats["unknown-fallback"] += 1
                    pred = None
                    break
                if all(close(p["y"], s["y"]) for p, s in zip(pred["segs"], segs)):
                    matched = True
                    break
            if not matched:
                stats["y-both-miss"] += 1
                problems.append({"case": case, "fixture": fixture, "layer": li, "type": "y-both-miss",
                                 "segs": segs, "pred_segs": pred["segs"] if pred else [],
                                 "canvas": pred["canvas_h"] if pred else None, "baseline": pred["baseline"] if pred else None})
                continue
            vertical_counts[vertical] += 1
            for si, (p, s) in enumerate(zip(pred["segs"], segs)):
                key = s["font"].split("px ", 1)[1].split(",")[0] + (" 粗" if s["font"].startswith("bold") else " 常规")
                font_stats = by_font.setdefault(key, Counter())
                ok_w = close(p["w"], s["w"])
                ok_h = p["h"] == s["h"]
                ok_x = close(p["x"], s["x"])
                stats["segments"] += 1
                stats["w-ok"] += ok_w
                stats["w-exact"] += p["w"] == s["w"]
                stats["h-ok"] += ok_h
                stats["x-ok"] += ok_x
                font_stats["n"] += 1
                font_stats["w-ok"] += ok_w
                font_stats["h-ok"] += ok_h
                record = {"case": case, "fixture": fixture, "layer": li, "seg": si, "type": s["type"],
                          "value": s["value"][:24], "font": s["font"],
                          "golden": {k: s[k] for k in ("x", "y", "w", "h")},
                          "pred": {k: p[k] for k in ("x", "y", "w", "h")}, "advance": p["width"]}
                details.append(record)
                if not (ok_w and ok_h and ok_x):
                    problems.append(record)
            stats["canvas-ok"] += math.isclose(pred["canvas_h"], layer_h, abs_tol=1e-6)
            stats["layers"] += 1
            if not math.isclose(pred["canvas_h"], layer_h, abs_tol=1e-6):
                problems.append({"case": case, "fixture": fixture, "layer": li, "type": "canvas",
                                 "golden": {"h": layer_h}, "pred": {"h": pred["canvas_h"]},
                                 "sample": pred["sample"]})

    return {"files": len(files), "stats": stats, "by_font": by_font, "fallback": fallback_chars, "problems": problems,
            "details": details, "templates_with_height": templates_with_height, "vertical": vertical_counts}


def report(r: dict, args) -> None:
    stats, by_font, problems, details = r["stats"], r["by_font"], r["problems"], r["details"]
    total_w = stats["segments"]
    print(f"文件 {r['files']}；文字图层 {stats['layers']}，分段 {total_w}（图标段 {sum(1 for d in details if d['type'] == 'img')}）")
    print(f"墨迹框取法 {args.bounds}；字号取法 {args.size}；合成粗体外扩 {args.embolden}；老式 kern 表 {'读' if LEGACY_KERN else '不读'}")
    print(f"  w 全等 {stats['w-ok']}/{total_w}（逐位相同 {stats['w-exact']}）；h 全等 {stats['h-ok']}/{total_w}；x 链全等 {stats['x-ok']}/{total_w}")
    print(f"  图层画布高全等 {stats['canvas-ok']}/{stats['layers']}；y 两种对齐都不对的图层 {stats['y-both-miss']}；"
          f"纵向对齐命中 {dict(r['vertical'])}")
    if stats["unknown-fallback"]:
        print(f"  没有登记系统回退的字符：{dict(r['fallback'])}")
    if stats["layer-template-mismatch"]:
        print(f"  图层数与启用的模板数不相等的文件：{stats['layer-template-mismatch']}（这些文件按顺序硬配）")
    print("按字体：")
    for key, c in sorted(by_font.items(), key=lambda kv: -kv[1]["n"]):
        print(f"  {key:20s} 段 {c['n']:4d}  w 全等 {c['w-ok']:4d}  h 全等 {c['h-ok']:4d}")
    if r["templates_with_height"]:
        print(f"模板自带高度的用例：{sorted(r['templates_with_height'])}")
    if problems:
        print(f"不一致 {len(problems)} 处，前 30 处：")
        for p in problems[:30]:
            if p["type"] in ("canvas", "y-both-miss"):
                print(f"  {p['case']}/{p['fixture']} 图层 {p['layer']} [{p['type']}] 黄金 {p.get('golden')} 预测 {p.get('pred')} {p.get('sample', '')}")
                if args.verbose and p["type"] == "y-both-miss":
                    for s, q in zip(p["segs"], p["pred_segs"]):
                        print(f"      {s['type']} {s['value'][:20]!r} 黄金 y={s['y']} h={s['h']} w={s['w']} | 预测 y={q['y']} h={q['h']} w={q['w']}")
            else:
                g, q = p["golden"], p["pred"]
                print(f"  {p['case']}/{p['fixture']} 图层 {p['layer']} 段 {p['seg']} {p['type']} {p['value']!r} | {p['font']}")
                print(f"      黄金 {g}  预测 {q}  前进宽度 {p['advance']:.6f}")
    else:
        print("全部一致。")
    if args.json:
        args.json.parent.mkdir(parents=True, exist_ok=True)
        slim = [{k: v for k, v in p.items() if k not in ("segs", "pred_segs")} for p in problems]
        args.json.write_text(json.dumps({"bounds": args.bounds, "size": args.size, "stats": dict(stats),
                                         "problems": slim, "details": details if args.verbose else []}, ensure_ascii=False))
        print(f"逐段结果写到 {args.json}")


if __name__ == "__main__":
    main()
