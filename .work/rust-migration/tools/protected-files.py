#!/usr/bin/env python3
"""登记与核对「本任务不得改动」的文件。

用法::

    uv run python3 protected-files.py snap <快照文件>
    uv run python3 protected-files.py check <快照文件>

派遣 omp 之前先 ``snap``，评审时 ``check``。快照记录两类内容：

- 受保护路径下每个文件的 sha256：rust-anything 桥接 crate、遗留 harness、对照脚本、语料元数据、
  豁免表、蓝图、根配置文件、rune 探针工程；
- git 已跟踪文件的状态（``git status --porcelain`` 与 ``git diff --numstat``），用来发现遗留源码被动过。

``check`` 重新计算后与快照逐行比较，列出内容变化、新增、删除与 git 状态差异；有任何差异时退出码为 1。
根 ``Cargo.toml`` 与 ``Cargo.lock`` 允许随任务登记依赖，不在这里管，由评审脚本另行比对。
评审人在 omp 运行期间改了受保护文件时，``check`` 会如实报出来，评审人自行辨认。
"""

from __future__ import annotations

import argparse
import hashlib
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
TOOLS = ".work/rust-migration/tools"
PROTECTED = [
    "rust",
    "scripts/legacy-batch",
    "probes/rune-probe/Cargo.toml",
    "probes/rune-probe/src",
    "probes/rune-probe/scripts",
    ".github/workflows/rust.yml",
    "rust-toolchain.toml",
    "deny.toml",
    "clippy.toml",
    "rustfmt.toml",
    f"{TOOLS}/compare-case.py",
    f"{TOOLS}/compare-exif.py",
    f"{TOOLS}/compare-render-steps.py",
    f"{TOOLS}/compare-text-layers.py",
    f"{TOOLS}/selftest-compare.py",
    f"{TOOLS}/check-default-config.py",
    f"{TOOLS}/make-corpus.py",
    f"{TOOLS}/calibrate-tolerances.py",
    ".work/rust-migration/parity-allowlist.json",
    ".work/rust-migration/BLUEPRINT.md",
    ".work/rust-migration/golden-meta",
    ".work/rust-migration/fixtures",
    ".work/rust-migration/tasks/T4/matrix",
    ".work/rust-migration/tasks/T4/exiftool-reference.md",
    f"{TOOLS}/text-reference.py",
    ".work/rust-migration/tasks/T6/measure-inputs.json",
    ".work/rust-migration/tasks/T6/measure-golden.json",
    ".work/rust-migration/tasks/T6/font-inventory.md",
]
PRUNED_DIRS = {"target", "node_modules", "__pycache__", ".rust-anything"}
PRUNED_SUFFIXES = (".node",)


def digest(path: Path) -> str:
    hasher = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            hasher.update(chunk)
    return hasher.hexdigest()


def file_hashes() -> list[str]:
    rows: list[str] = []
    for rel in PROTECTED:
        root = REPO / rel
        if not root.exists():
            continue
        if root.is_file():
            files = [root]
        else:
            files = sorted(
                path for path in root.rglob("*")
                if path.is_file() and path.suffix not in PRUNED_SUFFIXES
                and not PRUNED_DIRS.intersection(path.relative_to(root).parts)
            )
        rows.extend(f"{digest(path)}  {path.relative_to(REPO).as_posix()}" for path in files)
    return rows


def git_state() -> list[str]:
    lines: list[str] = []
    for command in (["git", "status", "--porcelain", "--untracked-files=no"], ["git", "diff", "--numstat"]):
        proc = subprocess.run(command, cwd=REPO, capture_output=True, text=True, check=True)
        lines.extend(line.rstrip("\n") for line in proc.stdout.splitlines())
    return lines


def snapshot() -> list[str]:
    return ["# files", *file_hashes(), "# git", *git_state()]


def split(lines: list[str]) -> tuple[dict[str, str], list[str]]:
    """把快照行拆成（文件哈希表，git 状态行）。"""
    files: dict[str, str] = {}
    git: list[str] = []
    section = None
    for line in lines:
        if line in ("# files", "# git"):
            section = line
            continue
        if not line:
            continue
        if section == "# files":
            sha, path = line.split("  ", 1)
            files[path] = sha
        elif section == "# git":
            git.append(line)
    return files, git


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("mode", choices=("snap", "check"))
    parser.add_argument("snapshot_file", type=Path)
    args = parser.parse_args()
    current = snapshot()

    if args.mode == "snap":
        args.snapshot_file.parent.mkdir(parents=True, exist_ok=True)
        args.snapshot_file.write_text("\n".join(current) + "\n", encoding="utf-8")
        print(f"已登记 {sum(1 for line in current if not line.startswith('#'))} 行到 {args.snapshot_file}")
        return 0

    if not args.snapshot_file.exists():
        print(f"找不到快照 {args.snapshot_file}，先 snap", file=sys.stderr)
        return 2
    old_files, old_git = split(args.snapshot_file.read_text(encoding="utf-8").splitlines())
    new_files, new_git = split(current)
    clean = True
    for path in sorted(old_files.keys() & new_files.keys()):
        if old_files[path] != new_files[path]:
            print(f"内容变了    {path}")
            clean = False
    for path in sorted(old_files.keys() - new_files.keys()):
        print(f"被删除      {path}")
        clean = False
    for path in sorted(new_files.keys() - old_files.keys()):
        print(f"新增        {path}")
        clean = False
    for line in old_git:
        if line not in new_git:
            print(f"git 状态消失 {line}")
            clean = False
    for line in new_git:
        if line not in old_git:
            print(f"git 状态新增 {line}")
            clean = False
    print(f"PROTECTED_CHECK {'PASS' if clean else 'FAIL'}（受保护文件 {len(new_files)} 个）")
    return 0 if clean else 1


if __name__ == "__main__":
    sys.exit(main())
