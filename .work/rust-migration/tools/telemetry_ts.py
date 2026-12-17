#!/usr/bin/env python3
"""migrate-to-rust telemetry 的 TypeScript 适配垫片。

migrate-to-rust 自带的 ``telemetry.py`` 只认 C / Fortran / Python / Java / shell / R
的源文件扩展名，不含 ``.ts`` ``.js`` ``.svelte``。对 yiyin 这种 TypeScript 仓库直接
调用 ``scan-codebase`` 会扫描到 0 个文件，普查结果失真。

本垫片在加载原脚本之后扩展它的扩展名集合，再把命令行参数原样转交，不修改 skill
目录里的任何文件。除 ``scan-codebase --phase before`` 之外，其余子命令的行为与原
脚本完全一致。

用法（与 ``telemetry.py`` 相同，只是换入口）::

    uv run python3 telemetry_ts.py init --telemetry <json> --project-name yiyin \
        --legacy-lang TypeScript
    uv run python3 telemetry_ts.py scan-codebase --phase before \
        --telemetry <json> --dir <只含手写源码的目录>

注意：原脚本的「内存/状态风险」计数把 ``new`` ``delete`` ``->`` ``static`` 当作风险，
这些关键字在 TypeScript 里的含义与 C 不同，该指标只能纵向对比，不能按字面解读。
"""

from __future__ import annotations

import importlib.util
import sys
from pathlib import Path

SKILL_SCRIPT = Path(
    "~/.agents/skills/migrate-to-rust/scripts/telemetry.py"
).expanduser()

TS_EXTS = {".ts", ".mts", ".cts", ".js", ".mjs", ".cjs", ".svelte", ".vue"}


def load_telemetry_module():
    """以模块方式加载 skill 自带的 telemetry.py，返回模块对象。"""
    spec = importlib.util.spec_from_file_location("migration_telemetry", SKILL_SCRIPT)
    if spec is None or spec.loader is None:
        raise SystemExit(f"无法加载 telemetry.py: {SKILL_SCRIPT}")
    module = importlib.util.module_from_spec(spec)
    sys.modules["migration_telemetry"] = module
    spec.loader.exec_module(module)
    return module


def main() -> int:
    telemetry = load_telemetry_module()
    telemetry.LEGACY_EXTS = telemetry.LEGACY_EXTS | TS_EXTS
    return telemetry.main(sys.argv[1:])


if __name__ == "__main__":
    sys.exit(main())
