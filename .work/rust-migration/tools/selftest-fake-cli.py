"""自检用的假 ``yiyin-cli``：只实现 ``layout``、``exif``、``text-geometry`` 三个子命令，用黄金转储冒充 Rust 输出。

- ``layout --geometry <geometry.json> --config <...>``：原样打印 ``geometry.json``。
- ``exif <图片>...``：对每张图，到环境变量 ``FAKE_GOLDEN`` 指向的用例目录下找 ``dump/<文件名去扩展名>/exif.json``，
  压成一行打印；找不到就打印 ``null``。
- ``text-geometry --geometry <geometry.json> …``：把 ``geometry.json`` 的 ``texts``（图标段的 ``src`` 只留文件名；
  转储里文本段没有 ``src`` 键）按 ``{"texts": […]}`` 压成一行打印。

环境变量 ``FAKE_PERTURB`` 指定扰动一处，供负向自检：

- ``bg.w``：布局的 ``bg.w`` 加 1。
- ``Model``：所有图的 ``Model`` 改成 ``TAMPERED``。
- ``seg.w``：每个夹具第一层第一段的 ``w`` 加 1。
- ``seg.font``：每个夹具第一层第一段的 ``font`` 改成 ``TAMPERED``。

由 ``selftest-compare.py`` 拼上解释器路径后调用，不单独运行。
"""

from __future__ import annotations

import argparse
import json
import os
import sys
from pathlib import Path


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("command", choices=("layout", "exif", "text-geometry"))
    parser.add_argument("images", nargs="*")
    parser.add_argument("--geometry", type=Path)
    parser.add_argument("--config", type=Path)
    parser.add_argument("--exif", type=Path)
    parser.add_argument("--font-dir", type=Path)
    parser.add_argument("--logo-dir", type=Path)
    args = parser.parse_args()
    perturb = os.environ.get("FAKE_PERTURB", "")

    if args.command == "layout":
        geometry = json.loads(args.geometry.read_text(encoding="utf-8"))
        if perturb == "bg.w":
            geometry["bg"]["w"] += 1
        print(json.dumps(geometry, ensure_ascii=False))
        return 0

    if args.command == "text-geometry":
        texts = json.loads(args.geometry.read_text(encoding="utf-8"))["texts"]
        for text in texts:
            for seg in text["segments"]:
                # 转储里只有图标段带 src；文本段没有这个键，产品契约里是空串，对照脚本两边都按空串比。
                if "src" in seg:
                    seg["src"] = seg["src"].rsplit("/", 1)[-1]
        first = texts[0]["segments"][0] if texts and texts[0]["segments"] else None
        if first is not None and perturb == "seg.w":
            first["w"] += 1
        if first is not None and perturb == "seg.font":
            first["font"] = "TAMPERED"
        print(json.dumps({"texts": texts}, ensure_ascii=False))
        return 0

    golden = Path(os.environ["FAKE_GOLDEN"])
    for image in args.images:
        path = golden / "dump" / Path(image).stem / "exif.json"
        exif = json.loads(path.read_text(encoding="utf-8")) if path.exists() else None
        if perturb == "Model" and isinstance(exif, dict):
            exif["Model"] = "TAMPERED"
        print(json.dumps(exif, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    sys.exit(main())
