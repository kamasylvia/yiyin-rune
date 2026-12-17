#!/usr/bin/env python3
"""用一个目录或一组图片跑遗留批量 harness，产出成品与转储，供评审对照。

用法::

    uv run python3 run-legacy-job.py --images <目录或图片> [--images ...] --out <输出目录> [--config '<json>']

``--images`` 给目录时取其中顶层的 jpg / jpeg / png / webp（不递归），给文件时原样使用。
``--config`` 是任务文件里的 ``config`` 对象，缺省为空对象，即遗留默认配置。

任务文件写到 ``<输出目录>/job.json``，harness 的输出写到 ``<输出目录>/run.log``。
遗留管线在个别图上失败时 harness 以非零退出，但成功任务的转储仍在盘上；本脚本照样以那个退出码结束，
调用方按需对照。

前置条件：仓库已经 ``yarn build`` 过（``dist-electron/`` 存在）。
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
IMAGE_SUFFIXES = (".jpg", ".jpeg", ".png", ".webp")
RUN_TIMEOUT_S = 1800


def collect(targets: list[Path]) -> list[Path]:
    images: list[Path] = []
    for target in targets:
        if target.is_dir():
            found = sorted(path for path in target.iterdir() if path.is_file() and path.suffix.lower() in IMAGE_SUFFIXES)
            if not found:
                raise SystemExit(f"{target} 下没有图片")
            images.extend(found)
        else:
            images.append(target)
    return images


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--images", type=Path, action="append", required=True, help="图片目录或图片路径，可重复")
    parser.add_argument("--out", type=Path, required=True, help="harness 的输出目录")
    parser.add_argument("--config", default="{}", help="任务配置（JSON 对象）")
    args = parser.parse_args()

    images = collect(args.images)
    stems = [path.stem for path in images]
    if len(set(stems)) != len(stems):
        raise SystemExit("输入文件去扩展名后同名，转储目录会互相覆盖")
    out_dir = args.out.resolve()
    out_dir.mkdir(parents=True, exist_ok=True)
    job = {"config": json.loads(args.config), "inputs": [str(path.resolve()) for path in images], "outDir": str(out_dir)}
    job_path = out_dir / "job.json"
    job_path.write_text(json.dumps(job, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")

    started = time.time()
    with (out_dir / "run.log").open("w", encoding="utf-8") as log:
        proc = subprocess.run(["yarn", "batch", "--job", str(job_path)], cwd=REPO, stdout=log, stderr=subprocess.STDOUT, timeout=RUN_TIMEOUT_S)
        log.write(f"\n[run-legacy-job] exit={proc.returncode} wall={time.time() - started:.1f}s\n")
    print(f"harness exit={proc.returncode}，{len(images)} 张图，用时 {time.time() - started:.1f}s，输出在 {out_dir}")
    return proc.returncode


if __name__ == "__main__":
    sys.exit(main())
