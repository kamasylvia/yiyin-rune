#!/usr/bin/env python3
"""生成 T4 用的 EXIF 矩阵图，并记录 exiftool 对每张图的打印串与原始值（T4 的参考表）。

用法::

    uv run --with pillow python3 make-exif-matrix.py            # 生成图片、清单与参考表
    uv run --with pillow python3 make-exif-matrix.py --attach-legacy <遗留 harness 的输出目录>
                                                            # 把遗留应用对每张图的最终 14 个字段并进清单

每张矩阵图由一张 400×300 的基础 JPEG 加上 exiftool 写入的一组标签构成，文件名去扩展名后互不重名。
清单写到 ``<out>/manifest.json``，是一个数组，每项含 ``file``、``tags``（写入的标签；带 ``#`` 的是按原始值写入）、
``write_log``（写入时 exiftool 的报错或警告，空串表示干净）、``expected`` 与 ``expected_input``
（遗留应用的最终输出：14 个字段，以及管线对这张图的输入元数据；由 ``--attach-legacy`` 填）与 ``exiftool``。
``exiftool`` 一项记录三样东西：

- ``legacy``：按遗留的解析方式得到的记录——默认文本输出按第一个冒号切成「标签名 : 值」，键去掉空格与
  斜杠，同名键后出现的覆盖先出现的。这就是遗留 ``formatExiftoolParseInfo`` 的输入；
- ``print``：``-j -a -G1`` 下各分组里相关标签的打印串，键形如 ``EXIF:FNumber``；
- ``raw``：``-j -a -G1 -n`` 下的原始值。

同时写出 ``<out>/../exiftool-reference.md``：每个目标标签一张「原始值 → 打印串」表。
基础图由固定内容生成，重复运行时图片逐字节一致。
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from collections import OrderedDict
from pathlib import Path

from PIL import Image, ImageDraw

REPO = Path(__file__).resolve().parents[3]
DEFAULT_OUT = REPO / ".work/rust-migration" / "tasks/T4/matrix"
SIZE = (400, 300)
FIELDS = [
    "Make", "Model", "LensMake", "LensModel", "FNumber", "ISO", "FocalLength", "FocalLengthIn35mmFormat",
    "ExposureTime", "DateTimeOriginal", "ExposureCompensation", "WhiteBalance", "ExposureProgram", "MeteringMode",
]
# 清单里顺带记录的辅助标签：方向与分辨率是管线要用的。
EXTRA_KEYS = ["Orientation", "XResolution", "YResolution", "ResolutionUnit", "ImageWidth", "ImageHeight"]
# 遗留键对应的 exiftool 标签名；Model 取的是 Composite 的 CameraModelName。
TAG_NAMES = {"Model": ["CameraModelName", "Model"], "ISO": ["ISO", "PhotographicSensitivity"]}
# 遗留从默认输出里取值时用的键与字段名不同的，只有 Model 一个。
LEGACY_KEY = {"Model": "CameraModelName"}
# 枚举型标签必须按数字写入：exiftool 默认把写入值当成打印名来反查（`-WhiteBalance=0` 会被拒写，
# `-Orientation=1` 反而匹配上 "Rotate 180"），加 `#` 后缀才按原始数字写。
NUMERIC_ONLY = {"WhiteBalance", "ExposureProgram", "MeteringMode", "Orientation", "ResolutionUnit"}
DROP_GROUPS = ("File:", "System:", "ExifTool:")

CAMERAS = {
    "nikon": ("NIKON CORPORATION", "NIKON Z 6_2", "NIKON", "NIKKOR Z 24-70mm f/2.8 S"),
    "sony": ("SONY", "ILCE-7M4", "SONY", "FE 24-70mm F2.8 GM II"),
    "canon": ("Canon", "Canon EOS R5", "Canon", "RF24-70mm F2.8 L IS USM"),
    "fuji": ("FUJIFILM", "X-T5", "FUJIFILM", "XF23mmF2 R WR"),
}


def base(camera: str = "nikon") -> dict[str, str]:
    make, model, lens_make, lens_model = CAMERAS[camera]
    return {
        "Make": make, "Model": model, "LensMake": lens_make, "LensModel": lens_model,
        "FNumber": "2.8", "ISO": "400", "FocalLength": "50", "FocalLengthIn35mmFormat": "50",
        "ExposureTime": "1/125", "DateTimeOriginal": "2024:01:02 03:04:05", "ExposureCompensation": "0",
        "WhiteBalance": "0", "ExposureProgram": "1", "MeteringMode": "5",
        "Orientation": "1", "XResolution": "72", "YResolution": "72", "ResolutionUnit": "2",
    }


def without(tags: dict[str, str], *keys: str) -> dict[str, str]:
    return {key: value for key, value in tags.items() if key not in keys}


def slug(value: str) -> str:
    return value.replace("+", "p").replace("-", "m").replace("/", "_").replace(".", "_")


def variations() -> list[tuple[str, dict[str, str]]]:
    """每个矩阵图的名字与要写入的标签。每张图都从干净的基础图写起，所以不写的标签就是不存在。"""
    out: list[tuple[str, dict[str, str]]] = [("noexif", {})]
    out += [(f"make-{key}", base(key)) for key in CAMERAS]
    out += [
        ("make-nikon-d850", {**base("nikon"), "Model": "NIKON D850"}),
        ("make-sony-a9m3", {**base("sony"), "Model": "ILCE-9M3"}),
        ("make-dji", {**base(), "Make": "DJI", "Model": "FC3582"}),
        ("make-apple", {**base(), "Make": "Apple", "Model": "iPhone 15 Pro"}),
    ]
    for key in CAMERAS:
        out += [(f"meter-{key}-{n}", {**base(key), "MeteringMode": str(n)}) for n in range(8)]
    out += [(f"eprog-{n}", {**base(), "ExposureProgram": str(n)}) for n in range(10)]
    out += [(f"wb-{n}", {**base(), "WhiteBalance": str(n)}) for n in range(3)]
    out += [(f"ec-{slug(v)}", {**base(), "ExposureCompensation": v})
            for v in ("-2", "-1.7", "-1", "-0.3", "-0", "0", "+0.3", "+1", "+1.7", "+2")]
    out += [(f"et-{slug(v)}", {**base(), "ExposureTime": v}) for v in ("1/8000", "1/250", "1/60", "0.3", "1", "2.5", "30")]
    out += [(f"fl-{slug(v)}", {**base(), "FocalLength": v}) for v in ("12", "12.5", "105.5")]
    out += [
        ("fl35-absent", without(base(), "FocalLengthIn35mmFormat")),
        ("fl35-0", {**base(), "FocalLengthIn35mmFormat": "0"}),
        ("fl35-36", {**base(), "FocalLengthIn35mmFormat": "36"}),
    ]
    out += [(f"fn-{slug(v)}", {**base(), "FNumber": v}) for v in ("1.2", "1.8", "2.8", "4", "11", "16")]
    out += [("iso-absent", without(base(), "ISO")), ("iso-100", {**base(), "ISO": "100"}), ("iso-6400", {**base(), "ISO": "6400"})]
    out += [
        # `#` 后缀表示按原始字符串写入，不经过 exiftool 的日期校验；真实文件里确实有这两种畸形日期。
        ("date-zero", {**base(), "DateTimeOriginal#": "0000:00:00 00:00:00"}),
        ("date-blank", {**base(), "DateTimeOriginal#": "    :  :     :  :  "}),
        ("date-dateonly", {**base(), "DateTimeOriginal#": "2024:01:02"}),
        ("date-subsec", {**base(), "SubSecTimeOriginal": "16"}),
        ("date-tz", {**base(), "OffsetTimeOriginal": "+08:00"}),
    ]
    out += [
        ("lens-absent", without(base(), "LensMake", "LensModel")),
        ("lens-model-only", without(base(), "LensMake")),
        ("lens-make-only", without(base(), "LensModel")),
    ]
    out += [(f"ori-{n}", {**base(), "Orientation": str(n)}) for n in range(1, 9)]
    out += [
        ("res-300", {**base(), "XResolution": "300", "YResolution": "300"}),
        ("res-absent", without(base(), "XResolution", "YResolution", "ResolutionUnit")),
        ("unit-1", {**base(), "ResolutionUnit": "1"}),
        ("unit-3", {**base(), "ResolutionUnit": "3"}),
    ]
    # 密度换算的数据点：锐化库（sharp）把三种单位换算成每英寸像素数的方式要从这里实测。
    for name, x, y, unit in (
        ("dens-u1-100", "100", "100", "1"), ("dens-u1-300", "300", "300", "1"), ("dens-u1-2", "2", "2", "1"),
        ("dens-u3-100", "100", "100", "3"), ("dens-u3-300", "300", "300", "3"),
        ("dens-u2-72_5", "72.5", "72.5", "2"), ("dens-u2-300_4", "300.4", "300.4", "2"),
        ("dens-xy", "300", "72", "2"), ("dens-yx", "72", "300", "2"),
        ("dens-u1-x1", "1", "72", "1"), ("dens-u1-y1", "72", "1", "1"),
    ):
        out.append((name, {**base(), "XResolution": x, "YResolution": y, "ResolutionUnit": unit}))

    # 第二批：真实照片里最常见、第一批没覆盖的取值。曝光补偿的三分之几与二分之几会被 exiftool 打印成分数；
    # 曝光时间写成分数的阈值在 0.25 秒附近；感光度超过 65535 要靠另一个标签；无效日期在遗留的宽松解析下会滚到相邻的一天。
    for v in ("1/3", "2/3", "4/3", "5/3", "-1/3", "-2/3", "1/2", "3/2", "-1/2", "1/4", "1/6", "7/3"):
        out.append((f"ec2-{slug(v)}", {**base(), "ExposureCompensation": v}))
    for v in ("0.25", "0.25001", "0.24", "0.2", "0.142857", "0.1", "0.06666667", "0.03333333", "0.0125", "0.00625",
              "0.002", "0.000333333", "0.000125", "0.5", "0.3333333333", "0.4", "0.7", "1.3", "1.6", "4"):
        out.append((f"et2-{slug(v)}", {**base(), "ExposureTime": v}))
    for v in ("1.0", "3.5", "5.6", "8", "22", "32", "0.95", "1.7", "2.0", "2.2", "10", "14"):
        out.append((f"fn2-{slug(v)}", {**base(), "FNumber": v}))
    for v in ("50", "320", "12800", "51200", "65535", "102400", "204800"):
        out.append((f"iso2-{v}", {**base(), "ISO": v}))
    for name, value in (
        ("date2-leap-ok", "2024:02:29 12:00:00"), ("date2-leap-bad", "2023:02:29 12:00:00"),
        ("date2-hour24", "2024:01:02 24:00:00"), ("date2-month13", "2024:13:01 10:00:00"),
        ("date2-second60", "2024:01:02 23:59:60"), ("date2-last-second", "1999:12:31 23:59:59"),
    ):
        out.append((name, {**base(), "DateTimeOriginal#": value}))
    return out


def make_base_image(path: Path) -> None:
    """固定内容的 400×300 JPEG：横向渐变加一个色块，方便确认方向处理是否正确。"""
    image = Image.new("RGB", SIZE)
    pixels = image.load()
    for x in range(SIZE[0]):
        shade = int(255 * x / (SIZE[0] - 1))
        for y in range(SIZE[1]):
            pixels[x, y] = (shade, int(255 * y / (SIZE[1] - 1)), 128)
    ImageDraw.Draw(image).rectangle((20, 20, 120, 80), fill=(255, 255, 0))
    image.save(path, "JPEG", quality=90)


def run(exiftool: Path, *args: str) -> tuple[int, str]:
    proc = subprocess.run([str(exiftool), *args], capture_output=True, text=True, timeout=120)
    return proc.returncode, proc.stdout + proc.stderr


def legacy_record(default_output: str) -> dict[str, str]:
    """照搬遗留 ``exiftoolParse``：按第一个冒号切，键去掉空格与斜杠，同名键后者覆盖前者。"""
    record: dict[str, str] = {}
    for line in default_output.split("\n"):
        head, sep, rest = line.partition(":")
        if not sep:
            continue
        key = "".join(ch for ch in head.strip() if not ch.isspace() and ch != "/")
        if key:
            record[key] = rest.strip()
    return {field: record[LEGACY_KEY.get(field, field)]
            for field in FIELDS + EXTRA_KEYS if LEGACY_KEY.get(field, field) in record}


def grouped(exiftool: Path, image: Path, numeric: bool) -> dict[str, str]:
    """``-j -a -G1``（可加 ``-n``）的输出压平成「组:标签 → 值」，去掉与文件系统有关的分组。"""
    code, output = run(exiftool, "-j", "-a", "-G1", *(["-n"] if numeric else []), str(image))
    if code != 0:
        return {"<error>": output.strip()[:200]}
    data = json.loads(output)[0]
    # SourceFile 是绝对路径，留着会让清单与生成位置有关。
    return {key: (json.dumps(value, ensure_ascii=False) if not isinstance(value, str) else value)
            for key, value in data.items()
            if not key.startswith(DROP_GROUPS) and key != "SourceFile"}


def final_value(item: dict, field: str) -> str:
    """遗留应用的最终输出：目标字段取 ``expected``，辅助标签取管线看到的输入元数据。没并入时为空串。"""
    if field in FIELDS:
        expected = item.get("expected")
        if expected is None:
            return "（全空，遗留返回 null）" if "expected" in item else ""
        return str(expected.get(field, ""))
    meta = item.get("expected_input")
    if not meta:
        return ""
    if field == "Orientation":
        return f"input.orientation={meta.get('orientation')}"
    if field == "ResolutionUnit":
        return f"input.density={meta.get('density')}"
    if field in ("XResolution", "YResolution"):
        return f"input.density={meta.get('density')}"
    return f"input.{field}={meta.get(field)}"


def write_reference(manifest: list[dict], path: Path) -> None:
    """每个目标标签一张「原始值 → 打印串 → 遗留最终输出」表，列出出现的图片。"""
    attached = any("expected" in item for item in manifest)
    lines = ["# exiftool 参考表（T4）", "",
             f"由 `make-exif-matrix.py` 对 `{len(manifest)}` 张矩阵图实测生成，exiftool 取自 `dist-electron/exiftool/`（12.79）。",
             "「原始值」是 `-j -a -G1 -n` 的输出，「打印串」是 `-j -a -G1` 的输出，「遗留看到的」是默认文本输出按遗留规则解析后的值"
             + ("，「遗留最终输出」是遗留应用对这张图给出的结果（目标字段是 14 个字段之一，辅助标签是管线看到的输入元数据）。" if attached else "。"),
             "带 `*` 的行是写入标签时 exiftool 报了警的图，见 `matrix/manifest.json` 的 `write_log`。", ""]
    for field in FIELDS + EXTRA_KEYS:
        names = TAG_NAMES.get(field, [field])
        rows: "OrderedDict[tuple[str, ...], list[str]]" = OrderedDict()
        for item in manifest:
            raw = " | ".join(f"{key}={value}" for key, value in item["exiftool"]["raw"].items() if key.rsplit(":", 1)[-1] in names)
            print_ = " | ".join(f"{key}={value}" for key, value in item["exiftool"]["print"].items() if key.rsplit(":", 1)[-1] in names)
            seen = item["exiftool"]["legacy"].get(field, "")
            key = (raw, print_, seen, final_value(item, field)) if attached else (raw, print_, seen)
            rows.setdefault(key, []).append(item["file"] + ("*" if item["write_log"] else ""))
        header = "| 原始值 | 打印串 | 遗留看到的 | 遗留最终输出 | 图片 |" if attached else "| 原始值 | 打印串 | 遗留看到的 | 图片 |"
        lines += [f"## {field}", "", header, "|---|---|---|---|" + ("---|" if attached else "")]
        for key, files in rows.items():
            shown = "、".join(files[:4]) + (f" 等 {len(files)} 张" if len(files) > 4 else "")
            cells = "".join(f" `{cell}` |" for cell in key)
            lines.append(f"|{cells} {shown} |")
        lines.append("")
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--out", type=Path, default=DEFAULT_OUT)
    parser.add_argument("--exiftool", type=Path, default=REPO / "dist-electron/exiftool/exiftool")
    parser.add_argument("--attach-legacy", type=Path, help="遗留 harness 的输出目录，其下 dump/<图名>/exif.json 是最终输出")
    args = parser.parse_args()
    manifest_path = args.out / "manifest.json"

    if args.attach_legacy:
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
        missing = []
        for item in manifest:
            dump = args.attach_legacy / "dump" / Path(item["file"]).stem
            if (dump / "exif.json").exists():
                item["expected"] = json.loads((dump / "exif.json").read_text(encoding="utf-8"))
                # 遗留管线对这张图的输入元数据（转正后的宽高、方向、密度），是 image_meta 的对照值。
                item["expected_input"] = json.loads((dump / "geometry.json").read_text(encoding="utf-8")).get("input")
            else:
                missing.append(item["file"])
        manifest_path.write_text(json.dumps(manifest, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
        write_reference(manifest, args.out.parent / "exiftool-reference.md")
        print(f"已并入 {len(manifest) - len(missing)}/{len(manifest)} 张图的遗留输出" + (f"；缺转储：{missing}" if missing else ""))
        return 0 if not missing else 1

    args.out.mkdir(parents=True, exist_ok=True)
    for stale in args.out.iterdir():
        if stale.suffix.lower() in (".jpg", ".json"):
            stale.unlink()
    base_image = args.out / ".base.jpg"
    make_base_image(base_image)

    manifest: list[dict] = []
    for name, tags in variations():
        image = args.out / f"{name}.jpg"
        shutil_copy(base_image, image)
        write_log = ""
        if tags:
            args_ = [f"-{key}{'#' if key in NUMERIC_ONLY else ''}={value}" for key, value in tags.items()]
            code, output = run(args.exiftool, "-overwrite_original", *args_, str(image))
            # 只留警告与错误；「1 image files updated」是常规提示。
            problems = [line for line in output.splitlines() if line.startswith(("Warning", "Error"))]
            if code != 0 or problems:
                write_log = f"exit={code} " + " | ".join(problems)[:300]
        _, default_output = run(args.exiftool, str(image))
        manifest.append({
            "file": image.name, "tags": tags, "write_log": write_log,
            "exiftool": {"legacy": legacy_record(default_output),
                         "print": grouped(args.exiftool, image, numeric=False),
                         "raw": grouped(args.exiftool, image, numeric=True)},
        })
    base_image.unlink()
    manifest_path.write_text(json.dumps(manifest, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    write_reference(manifest, args.out.parent / "exiftool-reference.md")
    flagged = [item["file"] for item in manifest if item["write_log"]]
    print(f"生成 {len(manifest)} 张矩阵图，清单 {manifest_path}" + (f"；写入时有报错或警告：{flagged}" if flagged else ""))
    return 0


def shutil_copy(source: Path, target: Path) -> None:
    target.write_bytes(source.read_bytes())


if __name__ == "__main__":
    sys.exit(main())
