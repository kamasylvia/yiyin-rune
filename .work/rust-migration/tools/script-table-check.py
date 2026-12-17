#!/usr/bin/env python3
"""一次性核对：参考模型切整形段用的文字系统表换成 HarfBuzz 自己的（近似 ``unicode-script`` 的取值）之后，
``measureText`` 黄金表是否仍然全部对上。Rust 侧（T6a）用的是 ``unicode-script``，与参考模型里的简化表不同，
这里确认两者在黄金表的全部用例上切出同样的段。

用法（仓库根目录）::

    uv run --with uharfbuzz --with fonttools --with numpy --with skia-python \
        python3 .work/rust-migration/tools/script-table-check.py
"""

from __future__ import annotations

import importlib.util
import json
import sys
from pathlib import Path

MIGRATION = Path(__file__).resolve().parent.parent
TASK = MIGRATION / "tasks/T6"


def main() -> int:
    spec = importlib.util.spec_from_file_location("text_reference", MIGRATION / "tools/text-reference.py")
    reference = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(reference)

    def script_of_codepoint(cp: int) -> str | None:
        buffer = reference.hb.Buffer()
        buffer.add_str(chr(cp))
        buffer.guess_segment_properties()
        # uharfbuzz 0.57 对通用与继承的字符报 None，其余报 HarfBuzz 的文字系统标签（如 "Latn"）。
        return buffer.script or None

    def scripts_of(text: str) -> list[str | None]:
        """与参考模型同一条并入规则，只换了取文字系统的函数：通用与继承的字符并入前面，词首并入后面。"""
        scripts = [script_of_codepoint(ord(ch)) for ch in text]
        resolved = list(scripts)
        last = None
        for i, script in enumerate(scripts):
            if script is None:
                resolved[i] = last if last is not None else next((s for s in scripts[i:] if s is not None), "")
            else:
                last = script
        return resolved

    # 以模块方式导入时不会走 main() 里的参数解析，定稿的字号取法要在这里手动设上。
    reference.SIZE_MODE = "f32-trunc"
    reference.scripts_of = scripts_of
    model = reference.Model("skia", "skia")
    pairs = json.loads((TASK / "measure-inputs.json").read_text(encoding="utf-8"))
    golden = json.loads((TASK / "measure-golden.json").read_text(encoding="utf-8"))["out"]
    stats, bad = reference.compare_measured(model, pairs, golden)
    reference.report_measured(stats, bad, True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
