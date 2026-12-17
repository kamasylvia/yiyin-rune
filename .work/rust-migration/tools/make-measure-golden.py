#!/usr/bin/env python3
"""生成 Rust 侧「文字测量」模块的黄金表：tasks/T6/measure-inputs.json 与 tasks/T6/measure-golden.json。

黄金表是 canvas ``measureText`` 的五个量（宽度、墨迹左右沿、墨迹上下沿），在 Chromium 112（Electron 24.8.8）
里用 probes/measure-probe 实录，不经过排版层。四步：

1. 用参考模型 ``tools/text-reference.py --dump-inputs`` 导出它量过的全部 (字体串, 文本) 对；
2. 补一批专门覆盖切词、空格归一、连字、字素簇与归一化分解、U+3000、老式字距、系统回退的文本，去掉含 emoji 的
   （Apple Color Emoji 是位图字体，轮廓路线量不了）；
3. 给每一对标上 ``system_fallback``：族列表里的字面画不了这个字素簇、要交给系统字体时为真。判据与 Blink 一致
   ——用候选字面整形，字素簇里出现 0 号字形就不算能画（归一化分解算在内，U+3000 被空格字形顶替也不算）；
   只有这些对的宽度按 0.01 像素容差验收，其余要求逐位相同；
4. 写 probes/measure-probe/inputs.json，跑探针录 golden.json，把两个文件拷进 tasks/T6/。

用法（仓库根目录，需要先 ``yarn build`` 过、内置字体在 ``web/assets/font/`` 下）::

    uv run --with uharfbuzz python3 tools/make-measure-golden.py
"""

from __future__ import annotations

import glob
import json
import shutil
import subprocess
import sys
import unicodedata
from pathlib import Path

import uharfbuzz as hb

TOOLS = Path(__file__).resolve().parent
MIGRATION = TOOLS.parent
REPO = MIGRATION.parents[1]
PROBE = MIGRATION / "probes/measure-probe"
TASK = MIGRATION / "tasks/T6"
FONT_DIR = REPO / "web/assets/font"

MODEL_DEPS = ["--with", "uharfbuzz", "--with", "fonttools", "--with", "numpy", "--with", "skia-python"]
EXTRA_TEXTS = [
    " fi fl", "f/ fi", "fjord office fluff waffle", "a\tb", "a  b", "a\u00a0b", "你好 世界", "你好，世界！", "  ", "ab",
    "café", "Ⅷ ⅷ", "—–·", "ffl ffi ffl", "ℤ 6 II", "ℤ", "κόσμε", "zj", "a\u200bb", "a\u00adb", "line1\nline2",
    " first", "last ", "w w", "www", "二〇二四 年", "℃ ㎏ ㎡", "① ②③", "x", "X",
]
# 2026-12-17 补：`κόσμε` 的机制查清之后（Chromium 不走系统回退，而是 HarfBuzz 归一化把 `ό` 分解成 `ο` 加组合重音，
# 字面分配按字素簇看整形结果），专门覆盖这几条规则的文本。
CLUSTER_TEXTS = [
    # 预组合字符在 PingFang SC 里没有、但规范分解的两半都有。
    "ό", "κόσμε", "άέήίύώ", "ΆΈΉΊΌΎΏ", "ΐΰ",
    "ǘ", "ǿ", "Ǽ", "ȅ", "ȃ", "ḧ", "ĵ", "ș", "ḋ", "ấ", "ợ", "ệ",
    # 基字加组合记号：能重新组合成预组合字形，或者留在分解形态。
    "e\u0301", "n\u0303", "o\u0323\u0301", "a\u0306\u0301", "u\u0323", "z\u0307", "q\u0303", "A\u20dd", "co\u0302te\u0301",
    # 表意文字空格：字体缺它时 HarfBuzz 用空格字形顶替，Blink 当作缺字交给下一个字体。
    "a\u3000b", "\u3000", " \u3000 ", "x\u3000y\u3000z",
    # 老式字距表：Neoneon 的 `kern` 表在 Chromium 112 里不应用，`AV` 的宽度要等于单字相加。
    "AV", "LTa", "Wa",
    # 真正走系统回退的字素簇。
    "ℤ", "한", "ж",
]
CLUSTER_FONTS = [
    "bold 100.02px PingFang SC, PingFang SC",
    "100.02px PingFang SC, PingFang SC",
    "italic 18.018px PingFang SC, PingFang SC",
    "bold 100.02px FrederickatheGreat, PingFang SC",
    "100.02px FrederickatheGreat, PingFang SC",
    "bold 100.02px Neoneon, PingFang SC",
]
# Apple Color Emoji 之类的位图字体：Emoji_Component 与 Extended_Pictographic 两个属性的区间（Unicode 15）。
EMOJI_RANGES = [
    (0x23, 0x23), (0x2A, 0x2A), (0x30, 0x39), (0xA9, 0xA9), (0xAE, 0xAE), (0x200D, 0x200D), (0x203C, 0x203C),
    (0x2049, 0x2049), (0x20E3, 0x20E3), (0x2122, 0x2122), (0x2139, 0x2139), (0x2194, 0x2199), (0x21A9, 0x21AA),
    (0x231A, 0x231B), (0x2328, 0x2328), (0x2388, 0x2388), (0x23CF, 0x23CF), (0x23E9, 0x23F3), (0x23F8, 0x23FA),
    (0x24C2, 0x24C2), (0x25AA, 0x25AB), (0x25B6, 0x25B6), (0x25C0, 0x25C0), (0x25FB, 0x25FE), (0x2600, 0x27FF),
    (0x2934, 0x2935), (0x2B05, 0x2B07), (0x2B1B, 0x2B1C), (0x2B50, 0x2B50), (0x2B55, 0x2B55), (0x3030, 0x3030),
    (0x303D, 0x303D), (0x3297, 0x3297), (0x3299, 0x3299), (0xFE0F, 0xFE0F), (0x1F000, 0x1FAFF), (0x1FC00, 0x1FFFD),
]
# 字面选择：族名 → 字体文件与各字重对应的字面序号（与 Rust 侧 `font/book.rs` 的规则相同）。
BUILTIN_FILES = {"春风楷": "春风楷.ttf", "千图小兔": "千图小兔体.ttf", "FrederickatheGreat": "FrederickatheGreat.ttf", "Neoneon": "Neoneon.otf"}
SYSTEM_FACES = {"PingFang SC": (None, {False: 3, True: 11}), "Menlo": ("/System/Library/Fonts/Menlo.ttc", {False: 0, True: 1})}


def has_emoji(text: str) -> bool:
    return any(lo <= ord(ch) <= hi for ch in text for lo, hi in EMOJI_RANGES)


def run(command: list[str]) -> None:
    print("$", " ".join(command))
    subprocess.run(command, cwd=REPO, check=True)


def pingfang_path() -> str:
    found = sorted(glob.glob("/System/Library/AssetsV2/**/PingFang.ttc", recursive=True))
    if not found:
        raise SystemExit("找不到 PingFang.ttc，没法给黄金表标 system_fallback")
    return found[0]


_FACES: dict[tuple[str, int], hb.Font] = {}


def face(path: str, index: int) -> hb.Font:
    key = (path, index)
    if key not in _FACES:
        _FACES[key] = hb.Font(hb.Face(hb.Blob.from_file_path(path), index))
    return _FACES[key]


def parse_font(font: str) -> tuple[bool, list[str]]:
    bold = font.startswith("bold ")
    rest = font[len("bold "):] if bold else font
    rest = rest[len("italic "):] if rest.startswith("italic ") else rest
    families = rest.split("px ", 1)[1] if "px " in rest else rest
    return bold, [name.strip().strip("\"'") for name in families.split(",")]


def candidate_faces(font: str) -> list[hb.Font]:
    """族列表里能在系统或字体目录里找到的字面，按出现顺序。"""
    bold, families = parse_font(font)
    faces = []
    for family in families:
        if family in BUILTIN_FILES:
            faces.append(face(str(FONT_DIR / BUILTIN_FILES[family]), 0))
        elif family in SYSTEM_FACES:
            path, indices = SYSTEM_FACES[family]
            faces.append(face(path or pingfang_path(), indices[bold]))
    return faces


def clusters(text: str) -> list[str]:
    """字素簇：一个基字加紧跟其后的记号（Mn、Mc、Me）；开头的记号各成一簇。"""
    groups: list[str] = []
    for ch in text:
        if unicodedata.category(ch) in ("Mn", "Mc", "Me") and groups:
            groups[-1] += ch
        else:
            groups.append(ch)
    return groups


def renders(font: hb.Font, cluster: str) -> bool:
    """用这个字面整形该字素簇后没有缺字字形。U+3000 被空格字形顶替也算缺字（Blink 的做法）。"""
    buffer = hb.Buffer()
    buffer.add_str(cluster)
    buffer.guess_segment_properties()
    hb.shape(font, buffer)
    glyphs = [info.codepoint for info in buffer.glyph_infos]
    if not glyphs or 0 in glyphs:
        return False
    space = font.get_nominal_glyph(0x20)
    return not (cluster == "\u3000" and space is not None and all(glyph == space for glyph in glyphs))


def needs_system_fallback(font: str, text: str) -> bool:
    faces = candidate_faces(font)
    return any(not any(renders(candidate, cluster) for candidate in faces) for cluster in clusters(text))


def main() -> int:
    TASK.mkdir(parents=True, exist_ok=True)
    dump = TASK / "measure-inputs.json"
    run(["uv", "run", "--quiet", *MODEL_DEPS, "python3", str(TOOLS / "text-reference.py"),
         "--bounds", "skia", "--size", "f32-trunc", "--embolden", "skia", "--dump-inputs", str(dump)])

    pairs = json.loads(dump.read_text(encoding="utf-8"))
    seen = {(p["font"], p["text"]) for p in pairs}
    targets = []
    for prefix in ("bold 134.16px PingFang", "bold 100.02px Neoneon", "bold 100.02px FrederickatheGreat",
                   "bold 100.02px 春风楷", "bold 100.02px 千图小兔", "italic "):
        targets += [f for f in sorted({p["font"] for p in pairs}) if f.startswith(prefix)][:1]
    for font in targets:
        for text in EXTRA_TEXTS:
            seen.add((font, text))
    for font in CLUSTER_FONTS:
        for text in CLUSTER_TEXTS:
            seen.add((font, text))
    kept = [
        {"font": font, "text": text, "system_fallback": needs_system_fallback(font, text)}
        for font, text in sorted(seen) if not has_emoji(text)
    ]
    fallback = sum(1 for item in kept if item["system_fallback"])
    PROBE.mkdir(parents=True, exist_ok=True)
    (PROBE / "inputs.json").write_text(json.dumps(kept, ensure_ascii=False, indent=0) + "\n", encoding="utf-8")
    print(f"模型导出 {len(pairs)} 对，补充并去掉含 emoji 的之后 {len(kept)} 对，其中要交给系统字体的 {fallback} 对")

    run([str(REPO / "node_modules/.bin/electron"), str(PROBE.relative_to(REPO))])
    shutil.copyfile(PROBE / "inputs.json", TASK / "measure-inputs.json")
    shutil.copyfile(PROBE / "golden.json", TASK / "measure-golden.json")
    golden = json.loads((TASK / "measure-golden.json").read_text(encoding="utf-8"))
    if len(golden["out"]) != len(kept):
        raise SystemExit("黄金表与输入条数不一致")
    print(f"写到 {TASK / 'measure-inputs.json'} 与 {TASK / 'measure-golden.json'}（{len(kept)} 对）")
    return 0


if __name__ == "__main__":
    sys.exit(main())
