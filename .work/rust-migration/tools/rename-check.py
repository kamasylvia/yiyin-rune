"""R0（核心 crate 改名）专用的核对工具：证明这次改名是纯机械替换。

背景：`crates/` 没有入 git，安全 hook 也不让拿 Bash 拷源码副本，所以没法在改名之后拿旧文件逐个比。
做法是改名**之前**把每个文件的内容做一次「预期替换」（`yiyin_core` 换成 `framing_core`，
`yiyin-core` 换成 `framing-core`，路径也照这个规则换），记下替换后内容的 sha256 与新路径；
改名之后再对盘上的文件算普通的 sha256，两边逐个比。全部相同就说明：除了名字，一个字节都没动。

用法（两条命令各发一次，输出目录由脚本自己建）：
    uv run python3 <本脚本> snap  <清单文件>        # 派遣前：记下预期替换后的哈希
    uv run python3 <本脚本> check <清单文件>       # omp 结束后：与盘上逐个比，并数残留的旧名

核对范围：`crates/` 全部文件、`rust/object-rs/` 与 `rust/translate-rs/` 全部文件（两个桥接 crate 按
路径依赖核心）、根 `Cargo.toml`、根 `Cargo.lock`。跳过 `target`、`node_modules`、`.git` 目录，以及
`*.node`（桥接 crate 的编译产物，符号里带旧名，重新构建时自然更新，不算源码）。
"""

from __future__ import annotations

import hashlib
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
DIR_ROOTS = ("crates", "rust/object-rs", "rust/translate-rs")
FILE_ROOTS = ("Cargo.toml", "Cargo.lock")
SKIP_DIRS = {"target", "node_modules", ".git"}
SKIP_SUFFIXES = (".node",)
REPLACEMENTS = ((b"yiyin_core", b"framing_core"), (b"yiyin-core", b"framing-core"))


def walk_files() -> list[Path]:
    files: list[Path] = []
    for root in DIR_ROOTS:
        base = REPO / root
        if not base.is_dir():
            continue
        for path in sorted(base.rglob("*")):
            if not path.is_file():
                continue
            parts = path.relative_to(REPO).parts
            if any(part in SKIP_DIRS for part in parts) or path.name.endswith(SKIP_SUFFIXES):
                continue
            files.append(path)
    for root in FILE_ROOTS:
        path = REPO / root
        if path.is_file():
            files.append(path)
    return sorted(files, key=lambda item: item.relative_to(REPO).as_posix())


def new_path(path: Path) -> str:
    return path.relative_to(REPO).as_posix().replace("yiyin-core", "framing-core")


def expected_bytes(data: bytes) -> bytes:
    for old, new in REPLACEMENTS:
        data = data.replace(old, new)
    return data


def snap(list_file: Path) -> int:
    lines = []
    for path in walk_files():
        digest = hashlib.sha256(expected_bytes(path.read_bytes())).hexdigest()
        lines.append(f"{digest}  {new_path(path)}\n")
    list_file.parent.mkdir(parents=True, exist_ok=True)
    list_file.write_text("".join(lines), encoding="utf-8")
    print(f"RENAME_SNAP 写入 {len(lines)} 条到 {list_file.relative_to(REPO) if list_file.is_relative_to(REPO) else list_file}")
    return 0


def check(list_file: Path) -> int:
    expected: dict[str, str] = {}
    for line in list_file.read_text(encoding="utf-8").splitlines():
        digest, _, path = line.partition("  ")
        expected[path] = digest
    actual: dict[str, str] = {}
    leftovers: list[str] = []
    for path in walk_files():
        rel = path.relative_to(REPO).as_posix()
        data = path.read_bytes()
        actual[rel] = hashlib.sha256(data).hexdigest()
        hits = sum(data.count(old) for old, _ in REPLACEMENTS)
        if hits:
            leftovers.append(f"{rel}（{hits} 处）")
    missing = sorted(set(expected) - set(actual))
    extra = sorted(set(actual) - set(expected))
    changed = sorted(path for path in set(expected) & set(actual) if expected[path] != actual[path])
    print(f"RENAME_CHECK 清单 {len(expected)} 条；盘上 {len(actual)} 个；缺 {len(missing)}，多 {len(extra)}，内容与预期替换不同 {len(changed)}")
    for path in missing:
        print(f"  缺        {path}")
    for path in extra:
        print(f"  多        {path}")
    for path in changed:
        print(f"  不同      {path}")
    print(f"OLD_NAME_LEFT 盘上还含旧名的文件 {len(leftovers)} 个")
    for item in leftovers:
        print(f"  残留      {item}")
    return 0 if not (missing or extra or changed or leftovers) else 1


def main() -> int:
    if len(sys.argv) != 3 or sys.argv[1] not in {"snap", "check"}:
        print(__doc__)
        return 2
    list_file = Path(sys.argv[2]).resolve()
    return snap(list_file) if sys.argv[1] == "snap" else check(list_file)


if __name__ == "__main__":
    raise SystemExit(main())
