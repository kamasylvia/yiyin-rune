"""定位「框架画出来的 1:1 图片与源文件不一样」的原因：颜色变换、整体位移，还是亚像素采样偏移。

只读，不写任何东西。用法：
    uv run --with pillow --with numpy python3 <本脚本> <compare-1x.png> <源图>

取 compare-1x.png 里 (232, 456) 起的 240x160 区域与源图比，依次做四件事：
1. 逐通道的平均差与差的分位数（看有没有系统性的颜色变换）；
2. 源图整体平移 -1、0、1 像素后比 PSNR（看有没有整数位移）；
3. 与「源图在横向、纵向、双向各错开半个像素」的三种模拟比 PSNR（看是不是亚像素采样偏移）；
4. 用相位相关估亚像素位移，并统计差值大的像素有多少落在源图的边缘上。
"""

from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
from PIL import Image

LEFT, TOP, WIDTH, HEIGHT = 232, 456, 240, 160


def load_rgb(path: Path) -> np.ndarray:
    with Image.open(path) as image:
        return np.asarray(image.convert("RGB"), dtype=np.float32)


def psnr(a: np.ndarray, b: np.ndarray) -> float:
    mse = float(np.mean((a - b) * (a - b)))
    if mse == 0.0:
        return float("inf")
    return 10.0 * np.log10(255.0 * 255.0 / mse)


def subpixel_shift(a: np.ndarray, b: np.ndarray, upsample: int = 64) -> tuple[float, float]:
    """相位相关估 b 相对 a 的位移（像素，带小数）。输入取亮度通道。"""
    ga = a.mean(axis=2)
    gb = b.mean(axis=2)
    ga = ga - ga.mean()
    gb = gb - gb.mean()
    window = np.outer(
        np.hanning(ga.shape[0]), np.hanning(ga.shape[1])
    ).astype(np.float32)
    fa = np.fft.fft2(ga * window)
    fb = np.fft.fft2(gb * window)
    cross = fb * np.conj(fa)
    cross /= np.abs(cross) + 1e-9
    coarse = np.fft.ifft2(cross).real
    peak_y, peak_x = np.unravel_index(int(np.argmax(coarse)), coarse.shape)
    shape_y, shape_x = ga.shape

    # 在粗峰附近做上采样的互功率谱（Guizar-Sicairos 的做法，只取峰邻域）。
    ry = (np.arange(upsample * 2 + 1) - upsample) / upsample
    kern_y = np.exp(-2j * np.pi * (peak_y + ry)[:, None] * np.arange(shape_y)[None, :] / shape_y)
    kern_x = np.exp(-2j * np.pi * np.arange(shape_x)[:, None] * (peak_x + ry)[None, :] / shape_x)
    local = np.real(kern_y @ cross @ kern_x)
    fine_y, fine_x = np.unravel_index(int(np.argmax(local)), local.shape)
    dy = peak_y + (fine_y - upsample) / upsample
    dx = peak_x + (fine_x - upsample) / upsample
    if dy > shape_y / 2:
        dy -= shape_y
    if dx > shape_x / 2:
        dx -= shape_x
    return float(dx), float(dy)


def main() -> int:
    if len(sys.argv) != 3:
        print(__doc__)
        return 2
    compare = load_rgb(Path(sys.argv[1]))
    crop = compare[TOP : TOP + HEIGHT, LEFT : LEFT + WIDTH, :]
    source = load_rgb(Path(sys.argv[2]))
    if source.shape != crop.shape:
        print(f"形状不一致：区域 {crop.shape}，源图 {source.shape}")
        return 1

    diff = crop - source
    with Image.open(Path(sys.argv[2])) as raw:
        info = {key: (len(value) if key == "icc_profile" else value) for key, value in raw.info.items()}
    print(f"源图文件里的 PNG 元数据：{info}")
    print(f"基准：区域对源图的 PSNR = {psnr(crop, source):.2f} dB，平均绝对差 = {np.abs(diff).mean():.2f}")
    print()
    print("1. 逐通道的平均差与分位数（区域减源图）")
    for index, name in enumerate("RGB"):
        channel = diff[:, :, index]
        quantiles = np.percentile(channel, [1, 25, 50, 75, 99])
        print(
            f"   {name}：平均 {channel.mean():+.2f}；1%/25%/50%/75%/99% 分位 "
            + "/".join(f"{value:+.1f}" for value in quantiles)
        )
    ratio = np.polyfit(source.ravel(), crop.ravel(), 1)
    print(f"   最小二乘：区域 ≈ {ratio[0]:.4f} × 源图 + {ratio[1]:+.2f}")

    print()
    print("2. 源图整体平移后比 PSNR（在重叠区域上）")
    for dy in (-1, 0, 1):
        for dx in (-1, 0, 1):
            sy = slice(max(0, dy), HEIGHT + min(0, dy))
            sx = slice(max(0, dx), WIDTH + min(0, dx))
            cy = slice(max(0, -dy), HEIGHT + min(0, -dy))
            cx = slice(max(0, -dx), WIDTH + min(0, -dx))
            value = psnr(crop[cy, cx], source[sy, sx])
            print(f"   dx={dx:+d} dy={dy:+d}：{value:.2f} dB")

    print()
    print("3. 与「错开半个像素」的模拟比 PSNR（各取能对齐的中间部分）")
    mid = (slice(1, -1), slice(1, -1))
    crop_mid = crop[mid]
    horizontal = (source[:, :-2] + source[:, 2:]) / 2.0
    vertical = (source[:-2, :] + source[2:, :]) / 2.0
    both = (source[:-2, :-2] + source[:-2, 2:] + source[2:, :-2] + source[2:, 2:]) / 4.0
    print(f"   横向错半像素：{psnr(crop_mid, horizontal[1:-1, :]):.2f} dB")
    print(f"   纵向错半像素：{psnr(crop_mid, vertical[:, 1:-1]):.2f} dB")
    print(f"   双向各错半像素：{psnr(crop_mid, both):.2f} dB")
    print(f"   不处理（源图本身）：{psnr(crop_mid, source[mid]):.2f} dB")

    print()
    dx, dy = subpixel_shift(source, crop)
    print(f"4. 相位相关估出的位移：dx = {dx:+.3f}，dy = {dy:+.3f}（区域相对源图）")
    gray = source.mean(axis=2)
    edge = np.zeros_like(gray, dtype=bool)
    edge[1:, :] |= np.abs(np.diff(gray, axis=0)) > 4.0
    edge[:, 1:] |= np.abs(np.diff(gray, axis=1)) > 4.0
    big = np.abs(diff).max(axis=2) > 8.0
    print(
        f"   差值超过 8 的像素占 {big.mean() * 100:.2f}%；其中落在边缘像素上的占 "
        f"{(big & edge).sum() / max(1, big.sum()) * 100:.1f}%（边缘像素本身占 {edge.mean() * 100:.1f}%）"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
