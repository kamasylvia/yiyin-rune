#!/usr/bin/env python3
"""把一张黄金文字图与几份重画结果上下叠起来（alpha 反相成黑字），裁左起一段放大，便于肉眼看差别的性质。

用法::

    uv run --with pillow python3 crop-compare.py <输出.png> <裁剪宽度> <黄金.png> <重画1.png> [<重画2.png> ...]
"""

from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw


def gray(path: str) -> Image.Image:
    alpha = np.asarray(Image.open(path).convert("RGBA"))[..., 3]
    return Image.fromarray(255 - alpha).convert("RGB")


def main() -> int:
    out, crop_width, paths = Path(sys.argv[1]), int(sys.argv[2]), sys.argv[3:]
    images = [gray(path) for path in paths]
    height = max(image.height for image in images)
    canvas = Image.new("RGB", (crop_width, (height + 4) * len(images)), (200, 60, 60))
    for i, image in enumerate(images):
        canvas.paste(image.crop((0, 0, crop_width, image.height)), (0, i * (height + 4)))
    canvas = canvas.resize((canvas.width * 3, canvas.height * 3), Image.NEAREST)
    draw = ImageDraw.Draw(canvas)
    for i, path in enumerate(paths):
        draw.text((6, i * (height + 4) * 3 + 6), Path(path).name[:60], fill=(0, 90, 200))
    out.parent.mkdir(parents=True, exist_ok=True)
    canvas.save(out)
    print(out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
