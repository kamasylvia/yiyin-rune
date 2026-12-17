#!/usr/bin/env python3
"""Chromium 112 对老式 ``kern`` 表（AAT 格式）的应用情况，与 HarfBuzz 15（rustybuzz 移植的同源版本）对照。

做法：对一批字族，在 Chromium 里量 ``AV``、``To`` 这类字母对的宽度，再量单字宽度；差值就是 Chromium 实际应用的字距。
同一字族用 HarfBuzz 15 整形两次（保留 AAT 表、去掉 AAT 表），看 Chromium 的差值与哪一个相同。

用法（仓库根目录）::

    uv run --with uharfbuzz --with fonttools --with pyobjc-framework-Cocoa --with pyobjc-framework-Quartz \\
        --with pyobjc-framework-CoreText python3 .work/rust-migration/runs/t6a-prep/omicron-probe/kern-compare.py [--rerun]
"""

from __future__ import annotations

import glob
import io
import json
import os
import subprocess
import sys
from pathlib import Path

import uharfbuzz as hb
from fontTools.ttLib import TTFont

HERE = Path(__file__).resolve().parent
MIGRATION = HERE.parents[2]
REPO = MIGRATION.parents[1]
SIZE = 100.02
PAIRS = ["AV", "To", "LT", "Wa", "Yo", "AW", "VA", "LY", "T.", "oW", "FA", "AT"]
SINGLES = sorted({ch for pair in PAIRS for ch in pair})
AAT_TAGS = ("morx", "mort", "kerx", "ankr", "feat", "kern", "trak", "lcar", "karr", "prop", "bsln")
BUILTIN = {
    "Neoneon": (str(REPO / "web/assets/font/Neoneon.otf"), 0),
    "春风楷": (str(REPO / "web/assets/font/春风楷.ttf"), 0),
    "千图小兔": (str(REPO / "web/assets/font/千图小兔体.ttf"), 0),
    "FrederickatheGreat": (str(REPO / "web/assets/font/FrederickatheGreat.ttf"), 0),
}
SYSTEM = ["PingFang SC", "Helvetica", "Helvetica Neue", "Times New Roman", "Menlo", "Arial", "Georgia", "Palatino", "Baskerville",
          "Didot", "Futura", "Avenir", "Gill Sans", "Optima", "Verdana", "Trebuchet MS", "Tahoma", "Courier New", "Hoefler Text",
          "SF Pro", "New York", "Lucida Grande", "SF Mono", "Superclarendon", "Athelas", "Charter", "Cochin", "Copperplate"]


def system_face(family: str):
    """CSS 字族 → (字体文件, 字面序号)，经 CoreText 找到 PostScript 名再在文件里按名匹配。"""
    import CoreText
    import Foundation

    font = CoreText.CTFontCreateWithName(family, SIZE, None)
    postscript = CoreText.CTFontCopyPostScriptName(font)
    url = CoreText.CTFontCopyAttribute(font, CoreText.kCTFontURLAttribute)
    if url is None:
        return None
    path = str(Foundation.CFURLCopyFileSystemPath(url, Foundation.kCFURLPOSIXPathStyle))
    return locate(path, postscript)


def locate(path: str, postscript: str):
    data = Path(path).read_bytes()
    count = int.from_bytes(data[8:12], "big") if data[:4] == b"ttcf" else 1
    for index in range(count):
        font = TTFont(path, fontNumber=index, lazy=True)
        for record in font["name"].names:
            if record.nameID == 6 and record.toUnicode() == postscript:
                return path, index
    return None


def advance(font: hb.Font, text: str) -> float:
    buffer = hb.Buffer()
    buffer.add_str(text)
    buffer.guess_segment_properties()
    hb.shape(font, buffer)
    return sum(position.x_advance for position in buffer.glyph_positions) / font.face.upem


def stripped_blob(path: str, index: int) -> hb.Blob:
    font = TTFont(path, fontNumber=index)
    for tag in AAT_TAGS:
        if tag in font:
            del font[tag]
    out = io.BytesIO()
    font.save(out)
    return hb.Blob(out.getvalue())


def main() -> int:
    inputs_path, golden_path = HERE / "inputs.json", HERE / "golden.json"
    families = list(BUILTIN) + SYSTEM
    if "--rerun" not in sys.argv:
        pairs = [{"font": f"{SIZE}px '{family}', 'PingFang SC'", "text": text} for family in families for text in SINGLES + PAIRS]
        inputs_path.write_text(json.dumps(pairs, ensure_ascii=False, indent=0) + "\n", encoding="utf-8")
        subprocess.run([str(REPO / "node_modules/.bin/electron"), str(HERE)], cwd=REPO, check=True,
                       env=dict(os.environ, YIYIN_REPO=str(REPO)))
    pairs = json.loads(inputs_path.read_text(encoding="utf-8"))
    golden = json.loads(golden_path.read_text(encoding="utf-8"))["out"]
    measured = {}
    for pair, gold in zip(pairs, golden):
        measured[(pair["font"], pair["text"])] = gold["width"] / SIZE
    print(f"HarfBuzz {hb.version_string()}；差值单位 em；「保留」= 带着原来的 AAT 表整形，「去掉」= 删掉 AAT 表再整形")
    tally = {"同保留": 0, "同去掉": 0, "都不是": 0}
    for family in families:
        base = f"{SIZE}px '{family}', 'PingFang SC'"
        located = BUILTIN.get(family) or system_face(family)
        if located is None:
            print(f"{family:20s} 找不到字体文件")
            continue
        path, index = located
        blob = hb.Blob.from_file_path(path)
        with_aat = hb.Font(hb.Face(blob, index))
        without = hb.Font(hb.Face(stripped_blob(path, index)))
        tables = sorted(tag for tag in AAT_TAGS if tag in TTFont(path, fontNumber=index, lazy=True))
        rows, verdicts = [], []
        for pair in PAIRS:
            chromium = measured[(base, pair)] - sum(measured[(base, ch)] for ch in pair)
            kept = advance(with_aat, pair) - sum(advance(with_aat, ch) for ch in pair)
            plain = advance(without, pair) - sum(advance(without, ch) for ch in pair)
            if abs(chromium - kept) < 1e-4 and abs(kept - plain) > 1e-4:
                verdict = "同保留"
            elif abs(chromium - plain) < 1e-4 and abs(kept - plain) > 1e-4:
                verdict = "同去掉"
            elif abs(kept - plain) <= 1e-4:
                verdict = "两种整形无差别"
            else:
                verdict = "都不是"
            verdicts.append(verdict)
            rows.append(f"{pair} Chromium {chromium:+.4f} 保留 {kept:+.4f} 去掉 {plain:+.4f} → {verdict}")
        summary = sorted(set(verdicts))
        for key in ("同保留", "同去掉", "都不是"):
            if key in summary:
                tally[key] += 1
        print(f"{family:20s} {Path(path).name} #{index}  AAT 表 {tables}  → {'、'.join(summary)}")
        for row in rows[:4]:
            print("    " + row)
    print(f"合计：{tally}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
