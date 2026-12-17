#!/usr/bin/env python3
"""给系统回退的字形补一批探针：在 Chromium 112 里量，再和 Rust 的 ``yiyin-cli measure`` 并排比。

看三件事：``ό`` 单独一个字时 Chromium 给的宽度和上沿是多少；直接写 ``Helvetica`` 字族时是不是同样的数
（是的话说明回退用的就是 Helvetica 的字面，差别出在 Rust 这边怎么读这个字形）；两个字、带相邻字时有没有额外的字距。

用法（仓库根目录）::

    uv run python3 .work/rust-migration/runs/t6a-prep/omicron-probe/run.py
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
MIGRATION = HERE.parents[2]
REPO = MIGRATION.parents[1]
FIELDS = ("width", "left", "right", "ascent", "descent")
FALLBACK_TEXTS = ["ό", "όό", "όκ", "κό", "κόσμε"]
HELVETICA_FONTS = [
    "100.02px Helvetica",
    "bold 100.02px Helvetica",
    "italic 100.02px Helvetica",
    "bold italic 100.02px Helvetica",
    "bold 134.16px Helvetica",
    "100.02px Helvetica Neue",
    "bold 100.02px Helvetica Neue",
]


def main() -> int:
    inputs_path = HERE / "inputs.json"
    golden_path = HERE / "golden.json"
    if "--rerun" not in sys.argv or not inputs_path.exists():
        corpus = json.loads((MIGRATION / "tasks/T6/measure-inputs.json").read_text(encoding="utf-8"))
        fallback_fonts = sorted({item["font"] for item in corpus if item["text"] == "κόσμε"})
        pairs = [{"font": font, "text": text} for font in fallback_fonts for text in FALLBACK_TEXTS]
        pairs += [{"font": font, "text": text} for font in HELVETICA_FONTS for text in ("ό", "κόσμε", "Ave")]
        inputs_path.write_text(json.dumps(pairs, ensure_ascii=False, indent=0) + "\n", encoding="utf-8")
        environment = dict(os.environ, YIYIN_REPO=str(REPO))
        subprocess.run([str(REPO / "node_modules/.bin/electron"), str(HERE)], cwd=REPO, check=True, env=environment)
    pairs = json.loads(inputs_path.read_text(encoding="utf-8"))
    golden = json.loads(golden_path.read_text(encoding="utf-8"))["out"]
    proc = subprocess.run(
        [str(REPO / "target/debug/yiyin-cli"), "measure", "--font-dir", str(REPO / "web/assets/font"), "--inputs", str(inputs_path)],
        capture_output=True, text=True, cwd=REPO, check=False)
    if proc.returncode != 0:
        print(f"yiyin-cli measure 退出码 {proc.returncode}: {proc.stderr[:300]}", file=sys.stderr)
        return 2
    ours = json.loads(proc.stdout)["out"]
    print(f"{'字体串':46s} {'文本':8s} {'量':7s} {'Chromium':>22s} {'Rust':>22s} {'差':>12s}")
    for pair, gold, rust in zip(pairs, golden, ours):
        for field in FIELDS:
            delta = rust[field] - gold[field]
            flag = "" if delta == 0 else ("  ≈" if abs(delta) <= 0.01 else "  ←")
            print(f"{pair['font']:46s} {pair['text']:8s} {field:7s} {gold[field]:22.10f} {rust[field]:22.10f} {delta:12.6f}{flag}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
