"""把目检要看的区域拼成对比图，供识图链路查看。输出写到评审记录目录，不碰探针目录。

用法：
    uv run --with pillow --with numpy python3 <本脚本> <素材目录> <gpui 的 out> <rune 的 out> <输出目录>

产出三张 JPEG：
- scaling-1of16.jpg：sonoma 缩到 1/16 的区域中央 188x188 的细节，四格分别是 gpui、rune、
  Lanczos 原值参照、Lanczos 转 sRGB 的参照，各放大 3 倍（最近邻，不引入新的平滑）；
- scaling-1of32.jpg：同上，取缩到 1/32 的整个区域；
- fonts.jpg：六行字体，gpui 在上、rune 在下，各放大 3 倍。
"""

from __future__ import annotations

import io
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

GAP = 12
LABEL = 22
ZOOM = 3


def crop(image: Image.Image, box: tuple[int, int, int, int]) -> Image.Image:
    return image.crop(box)


def lanczos(image: Image.Image, size: tuple[int, int]) -> Image.Image:
    if image.size == size:
        return image.copy()
    return image.resize(size, Image.Resampling.LANCZOS)


def grid(tiles: list[tuple[str, Image.Image]], columns: int) -> Image.Image:
    font = ImageFont.load_default(size=16)
    width = max(tile.width for _, tile in tiles)
    height = max(tile.height for _, tile in tiles)
    rows = (len(tiles) + columns - 1) // columns
    sheet = Image.new("RGB", (columns * width + (columns + 1) * GAP, rows * (height + LABEL) + (rows + 1) * GAP), "white")
    draw = ImageDraw.Draw(sheet)
    for index, (name, tile) in enumerate(tiles):
        column, row = index % columns, index // columns
        x = GAP + column * (width + GAP)
        y = GAP + row * (height + LABEL + GAP)
        draw.text((x, y + 2), name, fill="black", font=font)
        sheet.paste(tile, (x, y + LABEL))
    return sheet


def save(image: Image.Image, path: Path) -> None:
    buffer = io.BytesIO()
    image.save(buffer, format="JPEG", quality=92)
    path.write_bytes(buffer.getvalue())
    print(f"{path.name}：{image.width}x{image.height}，{len(buffer.getvalue()) / 1024:.0f} KB")


def main() -> int:
    if len(sys.argv) != 5:
        print(__doc__)
        return 2
    assets, gpui_out, rune_out, out_dir = (Path(item) for item in sys.argv[1:])
    out_dir.mkdir(parents=True, exist_ok=True)

    gpui = Image.open(gpui_out / "compare-1x.png").convert("RGB")
    rune = Image.open(rune_out / "compare-1x.png").convert("RGB")
    with Image.open(assets / "sonoma-6016.png") as source:
        raw = source.convert("RGB")
        profile = source.info.get("icc_profile")
        managed = raw
        if profile:
            managed = ImageCms_to_srgb(raw, profile)

    big = (24, 64, 400, 400)
    small = (24, 456, 212, 644)
    center = (94, 94, 282, 282)  # 376x376 区域中央的 188x188
    raw_big = lanczos(raw, (376, 376))
    managed_big = lanczos(managed, (376, 376))
    save(
        grid(
            [
                ("gpui", crop(gpui, big).crop(center).resize((188 * ZOOM, 188 * ZOOM), Image.Resampling.NEAREST)),
                ("rune", crop(rune, big).crop(center).resize((188 * ZOOM, 188 * ZOOM), Image.Resampling.NEAREST)),
                ("lanczos raw (no color mgmt)", crop(raw_big, center).resize((188 * ZOOM, 188 * ZOOM), Image.Resampling.NEAREST)),
                ("lanczos srgb (color managed)", crop(managed_big, center).resize((188 * ZOOM, 188 * ZOOM), Image.Resampling.NEAREST)),
            ],
            2,
        ),
        out_dir / "scaling-1of16.jpg",
    )

    raw_small = lanczos(raw, (188, 188))
    managed_small = lanczos(managed, (188, 188))
    save(
        grid(
            [
                ("gpui", crop(gpui, small).resize((188 * ZOOM, 188 * ZOOM), Image.Resampling.NEAREST)),
                ("rune", crop(rune, small).resize((188 * ZOOM, 188 * ZOOM), Image.Resampling.NEAREST)),
                ("lanczos raw (no color mgmt)", raw_small.resize((188 * ZOOM, 188 * ZOOM), Image.Resampling.NEAREST)),
                ("lanczos srgb (color managed)", managed_small.resize((188 * ZOOM, 188 * ZOOM), Image.Resampling.NEAREST)),
            ],
            2,
        ),
        out_dir / "scaling-1of32.jpg",
    )

    rows = (500, 440, 876, 604)
    save(
        grid(
            [
                ("gpui font rows x3", crop(gpui, rows).resize((376 * ZOOM, 164 * ZOOM), Image.Resampling.NEAREST)),
                ("rune font rows x3", crop(rune, rows).resize((376 * ZOOM, 164 * ZOOM), Image.Resampling.NEAREST)),
            ],
            1,
        ),
        out_dir / "fonts.jpg",
    )
    return 0


def ImageCms_to_srgb(image: Image.Image, profile: bytes) -> Image.Image:
    from PIL import ImageCms

    return ImageCms.profileToProfile(image, ImageCms.ImageCmsProfile(io.BytesIO(profile)), ImageCms.createProfile("sRGB"))


if __name__ == "__main__":
    raise SystemExit(main())
