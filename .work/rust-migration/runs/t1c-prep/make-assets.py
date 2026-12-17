"""给 GUI 对比屏准备两边框架共用的图片素材（PNG，免去两边 JPEG 解码器不同的干扰）。

    uv run --with pillow python3 runs/t1c-prep/make-assets.py

产物在 ``runs/t1c-prep/assets/``：

- ``sonoma-6016.png``：系统自带的壁纸 ``/System/Library/Desktop Pictures/Sonoma.heic`` 经 ``sips`` 转成 PNG（6016×6016，
  细节丰富；仓库里没有带细节的真实照片，README 的样图是大片平色）。对比屏里显示两处：376×376（正好十六分之一）与
  188×188（三十二分之一，文件队列缩略图的大小）。只在本机做测量用，不进仓库。
- ``native-240x160.png``：上一张正中的 240×160 裁切，对比屏里按原尺寸显示，用来看 1:1 时是否逐像素相同。
- ``preview-3576.png``：黄金成品 ``golden/default/output/sony_a7m4_square.jpg``（3576×3576，带印框与文字的合成结果），
  对比屏里缩到 357×357，用来看图里的文字缩小后糊不糊。
"""

from __future__ import annotations

import subprocess
from pathlib import Path

from PIL import Image

MIGRATION = Path(__file__).resolve().parents[2]
OUT = Path(__file__).resolve().parent / "assets"
SONOMA = Path("/System/Library/Desktop Pictures/Sonoma.heic")


def main() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    for stale in OUT.glob("*.png"):
        stale.unlink()
    subprocess.run(["sips", "-s", "format", "png", str(SONOMA), "--out", str(OUT / "sonoma-6016.png")], check=True,
                   capture_output=True)
    with Image.open(OUT / "sonoma-6016.png") as img:
        photo = img.convert("RGB")
    print(f"sonoma-6016.png {photo.size}")
    width, height = photo.size
    left, top = (width - 240) // 2, (height - 160) // 2
    photo.crop((left, top, left + 240, top + 160)).save(OUT / "native-240x160.png")
    print(f"native-240x160.png 裁自 ({left}, {top})")
    with Image.open(MIGRATION / "golden/default/output/sony_a7m4_square.jpg") as img:
        img.convert("RGB").save(OUT / "preview-3576.png")
        print(f"preview-3576.png {img.size}")
    for path in sorted(OUT.iterdir()):
        print(f"  {path.name}: {path.stat().st_size // 1024} KB")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
