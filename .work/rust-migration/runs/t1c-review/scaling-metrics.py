"""对比两个界面框架把大图缩小显示之后的清晰度，把「色彩管理」与「缩放质量」分开看。

只读，不写任何东西。用法：
    uv run --with pillow --with numpy python3 <本脚本> <素材目录> <框架名=输出目录> [<框架名=输出目录> ...]

素材 PNG 里可能带 ICC 配置。这里给每个区域准备两份参照，都用 Lanczos 缩到目标尺寸：
- 「原值」参照：直接拿文件里的像素值，不做色彩管理（解码器忽略 ICC 时应当得到这一份）；
- 「sRGB」参照：先用内嵌配置把素材转到 sRGB 再缩（解码器做色彩管理时应当得到这一份）。
每个框架取 `<输出目录>/compare-1x.png` 里的四个图片区域，报告它对两份参照的 PSNR，
并对其中更接近的那一份给出锐度比（区域与参照各自的平均梯度幅值之比，1.00 表示一样锐）。
"""

from __future__ import annotations

import io
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageCms

# 区域名 → (compare-1x.png 里的左、上、宽、高, 素材文件名, 目标宽, 目标高)
REGIONS = [
    ("sonoma 缩到 1/16", (24, 64, 376, 376), "sonoma-6016.png", 376, 376),
    ("sonoma 缩到 1/32", (24, 456, 188, 188), "sonoma-6016.png", 188, 188),
    ("原尺寸 240x160", (232, 456, 240, 160), "native-240x160.png", 240, 160),
    ("成品缩到约 1/10", (424, 64, 357, 357), "preview-3576.png", 357, 357),
]


def load_rgb(path: Path) -> np.ndarray:
    with Image.open(path) as image:
        return np.asarray(image.convert("RGB"), dtype=np.float32)


def gradient_magnitude(image: np.ndarray) -> float:
    """相邻像素差的平均幅值（三个通道一起算），当作锐度的代理量。"""
    dx = image[:, 1:, :] - image[:, :-1, :]
    dy = image[1:, :, :] - image[:-1, :, :]
    # 两个差分的形状差一行一列，取重叠的部分（去掉各自最后一行、最后一列）。
    return float(np.sqrt(dx[:-1, :, :] ** 2 + dy[:, :-1, :] ** 2).mean())


def psnr(a: np.ndarray, b: np.ndarray) -> float:
    mse = float(np.mean((a - b) * (a - b)))
    if mse == 0.0:
        return math.inf
    return 10.0 * math.log10(255.0 * 255.0 / mse)


def format_psnr(value: float) -> str:
    return "完全相同" if math.isinf(value) else f"{value:.2f}"


def main() -> int:
    if len(sys.argv) < 3:
        print(__doc__)
        return 2
    assets = Path(sys.argv[1])
    frameworks = []
    for item in sys.argv[2:]:
        name, _, out_dir = item.partition("=")
        frameworks.append((name, Path(out_dir)))

    srgb = ImageCms.createProfile("sRGB")
    raw_sources: dict[str, Image.Image] = {}
    managed_sources: dict[str, Image.Image] = {}
    for _, _, source, _, _ in REGIONS:
        if source in raw_sources:
            continue
        with Image.open(assets / source) as image:
            raw = image.convert("RGB")
            profile = image.info.get("icc_profile")
            if profile:
                description = ImageCms.getProfileDescription(
                    ImageCms.ImageCmsProfile(io.BytesIO(profile))
                ).strip()
                managed = ImageCms.profileToProfile(raw, ImageCms.ImageCmsProfile(io.BytesIO(profile)), srgb)
                print(f"素材 {source}：带 ICC 配置（{len(profile)} 字节，{description}），已生成转到 sRGB 的参照")
            else:
                managed = raw.copy()
                print(f"素材 {source}：不带 ICC 配置，两份参照相同")
            raw_sources[source] = raw
            managed_sources[source] = managed

    references: dict[tuple[str, str], np.ndarray] = {}
    for label, _, source, width, height in REGIONS:
        for kind, table in (("原值", raw_sources), ("sRGB", managed_sources)):
            image = table[source]
            if (width, height) == image.size:
                references[(kind, label)] = np.asarray(image, dtype=np.float32)
            else:
                references[(kind, label)] = np.asarray(
                    image.resize((width, height), Image.Resampling.LANCZOS), dtype=np.float32
                )

    crops: dict[tuple[str, str], np.ndarray] = {}
    for name, out_dir in frameworks:
        compare = load_rgb(out_dir / "compare-1x.png")
        for label, (left, top, width, height), _, _, _ in REGIONS:
            crops[(name, label)] = compare[top : top + height, left : left + width, :]

    print()
    print("| 区域 | " + " | ".join(f"{name}：对原值参照 | {name}：对 sRGB 参照 | {name}：锐度比" for name, _ in frameworks) + " |")
    print("|---|" + "---:|---:|---:|" * len(frameworks))
    for label, _, _, _, _ in REGIONS:
        cells = []
        for name, _ in frameworks:
            crop = crops[(name, label)]
            raw_value = psnr(crop, references[("原值", label)])
            managed_value = psnr(crop, references[("sRGB", label)])
            kind = "原值" if raw_value >= managed_value else "sRGB"
            ratio = gradient_magnitude(crop) / gradient_magnitude(references[(kind, label)])
            cells.append(f"{format_psnr(raw_value)} dB | {format_psnr(managed_value)} dB | {ratio:.3f}（对{kind}）")
        print(f"| {label} | " + " | ".join(cells) + " |")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
