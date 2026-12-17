"""列出更纱黑体合集（TTC）里等宽简体各字面的名字、字重与体积。

只读本机的字体文件，不写任何东西。用法：
    uv run --with fonttools --with lxml python3 <本脚本> <TTC 路径> [关键字]
关键字缺省是 "Mono SC"，只列出字体族名里含它的字面。体积是该字面全部表的长度之和，
相当于单独存成 TTF 的大小；合集里被多个字面共享的表会各算一次，所以总数偏大。
"""

from __future__ import annotations

import sys
from pathlib import Path


def name_of(face, name_id: int) -> str:
    best = ""
    best_rank = None
    for record in face["name"].names:
        if record.nameID != name_id:
            continue
        # 优先英文（0x409），其次是简体中文（0x804）。
        rank = {0x409: 0, 0x804: 1}.get(record.langID, 2)
        if best_rank is None or rank < best_rank:
            try:
                best = record.toUnicode()
            except UnicodeDecodeError:
                continue
            best_rank = rank
    return best


def table_total(face) -> int:
    total = 0
    for entry in face.reader.tables.values():
        length = getattr(entry, "length", None)
        if length is None and isinstance(entry, (tuple, list)) and len(entry) >= 2:
            length = entry[1]
        if isinstance(length, int):
            total += length
    return total


def main() -> int:
    if len(sys.argv) < 2:
        print(__doc__)
        return 2
    path = Path(sys.argv[1])
    keyword = sys.argv[2] if len(sys.argv) > 2 else "Mono SC"

    from fontTools.ttLib import TTCollection

    collection = TTCollection(str(path), lazy=True)
    rows = []
    for face in collection.fonts:
        typo_family = name_of(face, 16) or name_of(face, 1)
        if keyword.lower() not in typo_family.lower():
            continue
        os2 = face["OS/2"]
        italic = bool(face["head"].macStyle & 0x02) or bool(os2.fsSelection & 0x01)
        rows.append(
            (
                typo_family,
                name_of(face, 6),
                name_of(face, 1),
                name_of(face, 2),
                name_of(face, 17),
                os2.usWeightClass,
                italic,
                table_total(face),
            )
        )

    print(f"文件：{path.name}；合集里共 {len(collection.fonts)} 个字面；命中 {len(rows)} 个")
    print()
    print("| 字体族 | PostScript 名 | 旧式族名 | 旧式样式 | 样式 | 字重 | 斜体 | 单独存的大小 |")
    print("|---|---|---|---|---|---|---|---|")
    for row in sorted(rows):
        typo_family, ps_name, family, subfamily, style, weight, italic, size = row
        print(
            f"| {typo_family} | {ps_name} | {family} | {subfamily} | {style} | {weight} | "
            f"{'是' if italic else '否'} | {size / 1048576:.1f} MB |"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
