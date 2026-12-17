"""验证 compare-text-geometry.py 的已知偏差登记表：四种情形各跑一遍，结果写到标准输出。

每次全量对照要起 205 个 CLI 进程，而每个进程首次解析 PingFang 要等 2 到 4 秒（见 GOAL-STATE 的 Q14），
所以只对差异所在的两个用例跑变体（``--only``），带登记表的那一次才跑全量。

用法::

    uv run python3 runs/t6b-prep/verify-known.py
"""

from __future__ import annotations

import copy
import json
import subprocess
import sys
import time
from pathlib import Path

MIGRATION = Path(__file__).resolve().parents[2]
BASE = json.loads((MIGRATION / "tasks/T6b/known-deviations.json").read_text(encoding="utf-8"))
PREP = Path(__file__).resolve().parent
ONLY = "font-chunfeng,font-fredericka"


def run(label: str, known: Path | None, *, full: bool, json_out: Path | None = None) -> None:
    command = [sys.executable, str(MIGRATION / "tools/compare-text-geometry.py")]
    if not full:
        command += ["--only", ONLY]
    if known is not None:
        command += ["--known", str(known)]
    if json_out is not None:
        command += ["--json", str(json_out)]
    start = time.perf_counter()
    proc = subprocess.run(command, capture_output=True, text=True)
    print(f"[{label}] 退出码 {proc.returncode}，用时 {time.perf_counter() - start:.0f} 秒", flush=True)
    for line in proc.stdout.splitlines():
        if line.startswith(("font-chunfeng", "font-fredericka", "合计", "RESULT", "过期")) or line.startswith("    "):
            print("    " + line[:220])
    if proc.stderr.strip():
        print("    stderr: " + proc.stderr.strip()[:300])


def main() -> int:
    extra = copy.deepcopy(BASE)
    extra["entries"].append({"case": "font-chunfeng", "fixture": "dji_fc3582_small_dark3", "layer": 0,
                             "segment": 0, "field": "w", "max_delta": 1.0})
    extra_path = PREP / "known-extra.json"
    extra_path.write_text(json.dumps(extra, ensure_ascii=False, indent=1), encoding="utf-8")
    missing = copy.deepcopy(BASE)
    missing["entries"] = missing["entries"][1:]
    missing_path = PREP / "known-missing.json"
    missing_path.write_text(json.dumps(missing, ensure_ascii=False, indent=1), encoding="utf-8")

    run("两个用例，不带登记表", None, full=False)
    run("两个用例，带登记表", MIGRATION / "tasks/T6b/known-deviations.json", full=False)
    run("两个用例，多一条对不上的条目", extra_path, full=False)
    run("两个用例，少一条", missing_path, full=False)
    run("全量，带登记表", MIGRATION / "tasks/T6b/known-deviations.json", full=True,
        json_out=MIGRATION / "runs/T6b-layout/compare-text-geometry.json")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
