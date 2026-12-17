#!/usr/bin/env python3
"""盘点 T6 要用到的字体，写成 ``tasks/T6/font-inventory.md``。

用法::

    uv run --with fonttools python3 font-inventory.py

盘点对象：仓库内置的四个字体文件（``web/assets/font/``）与系统的 ``PingFang.ttc``。每个字面记录族名、
字重、倾斜、单位em、度量和一段样例文本的前进宽度。样例文本的前进宽度在同一个族的各字面之间是否相同，
决定了文字测量要不要选对字重。
"""

from __future__ import annotations

import hashlib
import subprocess
from pathlib import Path

from fontTools.ttLib import TTCollection, TTFont

REPO = Path(__file__).resolve().parents[3]
BUNDLED = sorted((REPO / "web/assets/font").glob("*.[ot]tf"))
# 新版 macOS 把 PingFang 放在按需下载的字体资源目录里，路径带一串版本相关的哈希，所以用通配去找。
SYSTEM = sorted(Path("/System/Library/Fonts").glob("PingFang*.ttc")) + sorted(
    Path("/System/Library/AssetsV2").glob("com_apple_MobileAsset_Font*/*/AssetData/PingFang.ttc"))
OUT = REPO / ".work/rust-migration/tasks/T6/font-inventory.md"
SAMPLE = "50mm f/2.8s ISO400 α7m4 QOSyYtl709 QSOPNYuiyl90 春风楷体壹印"


def names(font: TTFont) -> dict[str, str]:
    table = {}
    for record in font["name"].names:
        try:
            text = record.toUnicode()
        except UnicodeDecodeError:
            continue
        table.setdefault(record.nameID, text)
    return {"family": table.get(1, ""), "subfamily": table.get(2, ""), "full": table.get(4, ""), "postscript": table.get(6, "")}


def sample_advances(font: TTFont) -> tuple[str, int]:
    """样例文本逐字符的前进宽度（按 em 缩放后的字符串）的哈希，以及取到字形的人数。"""
    cmap = font.getBestCmap()
    units = font["head"].unitsPerEm
    hmtx = font["hmtx"]
    widths = []
    covered = 0
    for char in SAMPLE:
        glyph = cmap.get(ord(char))
        if glyph is None:
            widths.append("<缺>")
            continue
        covered += 1
        widths.append(f"{hmtx[glyph][0] / units:.6f}")
    return hashlib.sha256("|".join(widths).encode()).hexdigest()[:12], covered


def describe(font: TTFont, path: Path, index: int | None) -> dict:
    os2 = font["OS/2"]
    hhea = font["hhea"]
    cmap = font.getBestCmap()
    ideographs = sum(1 for code in range(0x4E00, 0xA000) if code in cmap)
    advances, covered = sample_advances(font)
    return {
        "file": path.name, "index": index, **names(font),
        "weight": os2.usWeightClass, "italic": round(float(font["post"].italicAngle), 2),
        "upem": font["head"].unitsPerEm, "glyphs": font["maxp"].numGlyphs,
        "hhea": f"{hhea.ascent}/{hhea.descent}/{hhea.lineGap}",
        "win": f"{os2.usWinAscent}/{os2.usWinDescent}", "typo": f"{os2.sTypoAscender}/{os2.sTypoDescender}/{os2.sTypoLineGap}",
        "ideographs": ideographs, "sample": advances, "covered": f"{covered}/{len(SAMPLE)}",
        "bold_synthetic_ok": font["fvar"] is not None if "fvar" in font else False,
    }


def main() -> None:
    rows: list[dict] = []
    for path in BUNDLED:
        with TTFont(path, lazy=True) as font:
            rows.append(describe(font, path, None))
    for path in SYSTEM:
        if not path.exists():
            continue
        collection = TTCollection(path, lazy=True)
        for index, font in enumerate(collection.fonts):
            rows.append(describe(font, path, index))

    lines = ["# 字体盘点（T6）", "",
             f"由 `tools/font-inventory.py` 生成。样例文本：`{SAMPLE}`。",
             "`样例宽度` 是样例文本逐字符前进宽度（按 em 缩放）的哈希：同一个族的几个字面哈希相同，就说明测量不依赖字重。", "",
             "| 文件 | 序号 | 族名 | 字面 | PostScript 名 | 字重 | 倾斜 | em | 字形数 | hhea 升/降/行距 | Win 升/降 | 统一表意文字 | 样例宽度 | 样例覆盖 |",
             "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|"]
    for r in rows:
        lines.append(
            f"| `{r['file']}` | {'' if r['index'] is None else r['index']} | {r['family']} | {r['subfamily']} | `{r['postscript']}` | "            f"{r['weight']} | {r['italic']} | {r['upem']} | {r['glyphs']} | {r['hhea']} | {r['win']} | {r['ideographs']} | "
            f"`{r['sample']}` | {r['covered']} |")
    lines.append("")
    by_family: dict[str, list[dict]] = {}
    for r in rows:
        by_family.setdefault(r["family"], []).append(r)
    lines.append("## 按族汇总")
    for family, members in by_family.items():
        hashes = {m["sample"] for m in members}
        verdict = "各字面的样例宽度相同，测量不依赖字重" if len(hashes) == 1 else "各字面的样例宽度不同，测量必须选对字重"
        lines.append(f"- **{family}**：{len(members)} 个字面，字重 {', '.join(str(m['weight']) for m in members)}。{verdict}。")
    lines.append("")
    lines.append("## 内置字体文件与文件名")
    for path in BUNDLED:
        lines.append(f"- `{path.name}`")
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"写入 {OUT}（{len(rows)} 个字面）")
    print(subprocess.run(["sw_vers", "-productVersion"], capture_output=True, text=True).stdout.strip())


if __name__ == "__main__":
    main()
