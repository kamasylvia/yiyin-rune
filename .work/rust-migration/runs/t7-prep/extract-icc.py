"""从黄金成品里抽出遗留恒写进成品的 sRGB 配置，存成参照文件。

遗留（sharp 0.32.6 / libvips 8.14.2）在 ``withMetadata`` 时经 ``icc_transform("srgb", …)`` 给成品附加一份 lcms 生成的
sRGB 配置——黄金输入本身没有 ICC，成品里却有 6924 字节的 APP2 ICC。Rust 版要写出同一份字节，所以先把它抽出来。

    uv run python3 runs/t7-prep/extract-icc.py

输出：``golden-meta/libvips-srgb.icc``，并在标准输出报告 JPEG 侧与 WebP 侧抽出的两份是否相同。

.. note::
    不要在 ``golden-meta/`` 下建子目录放它：crate 里的对照测试（``geometry_parity``、``text_geometry_parity``）把
    ``golden-meta/`` 的一级子目录逐个当成用例读 ``effective-config.json``，多一个子目录测试就会 panic
    （2026-12-17 放在 ``golden-meta/icc/`` 时出过，T6c 的 omp 为此给两个测试加了「配置缺失就跳过」）。
"""

from __future__ import annotations

import hashlib
import struct
from pathlib import Path

MIGRATION = Path(__file__).resolve().parents[2]
GOLDEN = MIGRATION / "golden"


def jpeg_icc(path: Path) -> bytes | None:
    data = path.read_bytes()
    assert data[:2] == b"\xff\xd8", "不是 JPEG"
    position = 2
    chunks: dict[int, bytes] = {}
    while position + 4 <= len(data):
        if data[position] != 0xFF:
            break
        marker = data[position + 1]
        if marker == 0xDA:
            break
        length = struct.unpack(">H", data[position + 2:position + 4])[0]
        payload = data[position + 4:position + 2 + length]
        if marker == 0xE2 and payload.startswith(b"ICC_PROFILE\x00"):
            seq, total = payload[12], payload[13]
            chunks[seq] = payload[14:]
        position += 2 + length
    return b"".join(chunks[key] for key in sorted(chunks)) if chunks else None


def webp_icc(path: Path) -> bytes | None:
    data = path.read_bytes()
    assert data[:4] == b"RIFF" and data[8:12] == b"WEBP", "不是 WebP"
    position = 12
    while position + 8 <= len(data):
        tag = data[position:position + 4]
        size = struct.unpack("<I", data[position + 4:position + 8])[0]
        if tag == b"ICCP":
            return data[position + 8:position + 8 + size]
        position += 8 + size + (size & 1)
    return None


def main() -> int:
    jpeg = jpeg_icc(GOLDEN / "default/output/sony_a7m4_square.jpg")
    webp = webp_icc(GOLDEN / "webp/output/sony_a7m4_square.webp")
    if jpeg is None:
        print("黄金 JPEG 成品里没有 APP2 ICC")
        return 1
    print(f"JPEG 侧：{len(jpeg)} 字节，sha256 {hashlib.sha256(jpeg).hexdigest()[:16]}，含 lcms 标记 {b'lcms' in jpeg}")
    if webp is not None:
        print(f"WebP 侧：{len(webp)} 字节，sha256 {hashlib.sha256(webp).hexdigest()[:16]}，与 JPEG 侧相同 {webp == jpeg}")
    else:
        print("黄金 WebP 成品里没有 ICCP 块，或找不到文件")
    target = MIGRATION / "golden-meta/libvips-srgb.icc"
    target.write_bytes(jpeg)
    print(f"已写入 {target.relative_to(MIGRATION)}")
    # 顺带核一下黄金 JPEG 成品的采样因子与量化表规模，给 T7 任务书引用。
    data = (GOLDEN / "default/output/sony_a7m4_square.jpg").read_bytes()
    position = 2
    while position + 4 <= len(data):
        marker = data[position + 1]
        if marker == 0xDA:
            break
        length = struct.unpack(">H", data[position + 2:position + 4])[0]
        payload = data[position + 4:position + 2 + length]
        if marker in (0xC0, 0xC1, 0xC2) and len(payload) >= 6:
            components = payload[5]
            # 分量说明从 payload[6] 起，每分量 3 字节：分量号、采样因子（高 4 位横向、低 4 位纵向）、量化表号。
            factors = [(payload[7 + 3 * i] >> 4, payload[7 + 3 * i] & 15) for i in range(components)]
            print(f"SOF{marker - 0xC0}：{struct.unpack('>H', payload[1:3])[0]}×{struct.unpack('>H', payload[3:5])[0]}，分量数 {components}，采样因子 {factors}")
        position += 2 + length
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
