"""T2b 手写输入生成器：生成 exif 与 normalize 两组 rust-anything `--inputs` JSONL。

用法（仓库根）：
    uv run python3 .work/rust-migration/tasks/T2b/gen_inputs.py
"""

from __future__ import annotations

import copy
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]

UNDEF = {"$undefined": True}
NAN = {"$num": "NaN"}

EXIF_KEYS = [
    "Make",
    "Model",
    "LensMake",
    "LensModel",
    "FNumber",
    "ISO",
    "FocalLength",
    "FocalLengthIn35mmFormat",
    "ExposureTime",
    "DateTimeOriginal",
    "ExposureCompensation",
    "WhiteBalance",
    "ExposureProgram",
    "MeteringMode",
]

GOLDEN = ROOT / ".work/rust-migration/golden/default/dump/sony_a7m4_square/exif.json"
BASE = json.loads(GOLDEN.read_text(encoding="utf-8"))

MAKE_MODEL_COMBOS: list[tuple[str, str]] = []
for model in [
    "NIKON Z 6_2",
    "NIKON Z 6_3",
    "NIKON Z fc",
    "NIKON Zf",
    "NIKON Z 8",
    "COOLPIX P1000",
    "Z 30",
    "Z",
    "",
]:
    MAKE_MODEL_COMBOS.append(("NIKON CORPORATION", model))

for model in ["ILCE-7M4", "ILCE-7RM5", "DSC-RX100M7", "ILCE-1", ""]:
    MAKE_MODEL_COMBOS.append(("SONY", model))

for make in ["Canon", "FUJIFILM", "DJI", "Apple", "Panasonic", "LEICA"]:
    for model in [
        "Canon EOS R5",
        "X-T5",
        "FC3582",
        "iPhone 15 Pro",
        "DC-S5",
        "M11",
    ]:
        MAKE_MODEL_COMBOS.append((make, model))

MAKE_MODEL_COMBOS += [
    (" NIKON ", "NIKON Z 6_2"),
    ("nikon", "NIKON Z 6_2"),
    ("NIKON CORPORATION", "NIKON Z 6_2"),
    ("NIKON CORPORATION", "NIKON Z 6_3"),
]

NUMERIC_FIELDS = [
    "ExposureTime",
    "FNumber",
    "FocalLength",
    "FocalLengthIn35mmFormat",
    "ISO",
    "ExposureCompensation",
]
NUMERIC_VALUES = [
    "2.8",
    2.8,
    "1/125",
    0.008,
    "0.008",
    0.5,
    "0.5",
    "0.033333",
    1,
    "1",
    0,
    "0",
    "",
    None,
    UNDEF,
    "abc",
    "-1",
    "1e3",
    "Infinity",
    NAN,
]

TEXT_FIELDS = [
    "DateTimeOriginal",
    "WhiteBalance",
    "ExposureProgram",
    "MeteringMode",
    "LensMake",
    "LensModel",
]
METERING_EXTRAS = [
    "Evaluative",
    "Multi-segment",
    "Spot",
    "Partial",
    "Average",
    "Center-weighted average",
    "Highlight-weighted",
    "Multi",
    "Pattern",
    "Center",
]


def with_field(field: str, value: object) -> dict:
    exif = copy.deepcopy(BASE)
    exif[field] = value
    return exif


def make_exif(make: str, model: str) -> dict:
    exif = copy.deepcopy(BASE)
    exif["Make"] = make
    exif["Model"] = model
    return exif


def build_exif_inputs() -> list[dict]:
    cases: list[dict] = []

    for make, model in MAKE_MODEL_COMBOS:
        exif = make_exif(make, model)
        cases.append({"fn": "formatField", "args": [exif, "Model"]})
        cases.append({"fn": "formatField", "args": [exif, "Make"]})
        cases.append({"fn": "formatAll", "args": [exif]})

    for field in NUMERIC_FIELDS:
        for value in NUMERIC_VALUES:
            exif = with_field(field, value)
            cases.append({"fn": "formatField", "args": [exif, field]})
            cases.append({"fn": "formatAll", "args": [exif]})

    for field in TEXT_FIELDS:
        normal = BASE[field]
        for value in [normal, "", None, UNDEF, f"  {normal}  "]:
            exif = with_field(field, value)
            cases.append({"fn": "formatField", "args": [exif, field]})
            cases.append({"fn": "formatAll", "args": [exif]})

    for value in METERING_EXTRAS:
        exif = with_field("MeteringMode", value)
        cases.append({"fn": "formatField", "args": [exif, "MeteringMode"]})

    cases.append({"fn": "formatField", "args": [copy.deepcopy(BASE), "NoSuch"]})
    cases.append({"fn": "formatField", "args": [copy.deepcopy(BASE), "make"]})
    return cases


def build_normalize_inputs() -> list[dict]:
    model_path = ROOT / ".work/rust-migration/p1/normalize-model.json"
    model = json.loads(model_path.read_text(encoding="utf-8"))
    model_temps = model["temps"]
    model_fields = model["tempFields"]

    origins: list[object] = []

    # 1. 空对象
    origins.append({})

    # 2. 只有 options 且只有两三个键
    origins.append({"options": {"quality": 90, "output_format": "png"}})
    origins.append({"options": {"radius": 5, "bg_rate": {"w": 10, "h": 20}, "font": "Arial"}})
    origins.append({"options": {"quality": 0}})
    origins.append({"options": {"shadow_show": False, "bg_blur": 50, "text_margin": 0.1}})
    origins.append({"options": {"solid_color": "#000", "landscape": True}})

    # 3. temps 模板带模型里没有的键（height 等）
    t0 = copy.deepcopy(model_temps[0])
    t0["height"] = 120
    origins.append({"temps": [t0]})
    t1 = copy.deepcopy(model_temps[1])
    t1["height"] = 300
    t1["extraTop"] = "x"
    origins.append({"temps": [t0, t1]})
    t2 = copy.deepcopy(model_temps[2])
    t2["height"] = 0
    t2["font"] = {**t2["font"], "lineHeight": 1.5}
    origins.append({"temps": [t2]})
    origins.append({"temps": [{"key": "make-model", "temp": "{Make} {Model}", "height": 99}]})
    origins.append({"temps": [{"key": "custom", "temp": "{ISO}", "use": True, "height": 50}]})

    # 4. tempFields 数组混入非对象元素与缺少大半键的对象
    origins.append({"tempFields": ["abc", 42, {"key": "Make", "name": "Logo"}]})
    origins.append({"tempFields": [None, True, {"key": "ISO"}]})
    origins.append({"tempFields": [{"key": "Make", "font": {"size": 4}}]})
    origins.append({"tempFields": [{}, {}, "x"]})
    origins.append({"customTempFields": [123, "y", {"key": "c1", "value": "v"}]})

    # 5. 数值字段写成字符串、bg_rate 写成数组、versionUpdateInfo 为 null
    origins.append({"options": {"quality": "90"}})
    origins.append({"options": {"bg_rate": [10, 20]}})
    origins.append({"versionUpdateInfo": None})
    origins.append({"options": {"quality": "90", "bg_rate": [10, 20]}, "versionUpdateInfo": None})
    origins.append({"options": {"radius": "2.5", "shadow": "6", "bg_blur": "100"}})
    origins.append({"versionUpdateInfo": {"version": "old", "checkDate": "2024", "downloadLink": "https://example.com"}})

    # 6. 顶层多余键、options 为字符串
    origins.append({"extra": "x", "foo": 1, "bar": {"nested": True}, "options": "not-an-object"})
    origins.append({"options": "string", "tempFields": [], "versionUpdateInfo": {"version": "old", "checkDate": 1, "extra": "x"}})
    origins.append({"unknownTop": [1, 2, 3], "options": {"quality": 80}})

    # 追加：逐项覆盖嵌套结构，增加用例数
    option_overrides = [
        {"iot": True},
        {"landscape": True},
        {"solid_bg": True, "solid_color": "#123456"},
        {"origin_wh_output": True},
        {"radius": 0},
        {"radius_show": False},
        {"shadow": 12, "shadow_show": True},
        {"bg_rate_show": True, "bg_rate": {"w": 5}},
        {"font": "Noto Sans"},
        {"main_img_w_rate": 80},
        {"text_margin": 0.8},
        {"quality": 100},
        {"output_format": "webp"},
        {"mini_top_bottom_margin": 4},
        {"bg_blur": 0},
        {"preview_show": True},
        {"preview_pane_width_ratio": 0.3, "preview_pane_height_ratio": 0.6},
    ]
    for opts in option_overrides:
        origins.append({"options": opts})
        origins.append({"options": {**model["options"], **opts}})

    for i, field_item in enumerate(model_fields[:8]):
        sparse = {"key": field_item["key"]}
        if i % 2 == 0:
            sparse["value"] = "x"
        origins.append({"tempFields": [sparse]})
        full = copy.deepcopy(field_item)
        full["use"] = True
        full["extraField"] = i
        origins.append({"tempFields": [full]})

    origins.append({"font": {"path": "/tmp/font.json", "map": {"a": 1}}})
    origins.append({"font": {"map": {"PingFang SC": {}}}})
    origins.append({"versionUpdateInfo": {"version": "2.0.0"}})
    origins.append({"versionUpdateInfo": {"downloadLink": "", "checkDate": 0}})
    origins.append({"versionUpdateInfo": {}})
    origins.append({"tempFields": [], "customTempFields": []})
    origins.append({"temps": []})
    origins.append({"options": {"bg_rate": {"w": "10", "h": "20"}}})
    origins.append({"options": {"bg_rate": {}}})
    origins.append({"dir": "/custom/config.json", "output": "/custom/out", "cacheDir": "/custom/cache"})
    origins.append({"staticDir": "/custom/static", "font": {"dir": "/custom/font"}})
    origins.append({"options": None})
    origins.append({"temps": None})
    origins.append({"tempFields": None, "customTempFields": None})
    origins.append({"version": None, "dir": None})

    cases = [{"fn": "normalizeConfig", "args": [origin, copy.deepcopy(model)]} for origin in origins]
    return cases


def main() -> None:
    exif_cases = build_exif_inputs()
    normalize_cases = build_normalize_inputs()

    exif_path = HERE / "inputs-exif.jsonl"
    normalize_path = HERE / "inputs-normalize.jsonl"
    exif_path.write_text("".join(json.dumps(c, ensure_ascii=False) + "\n" for c in exif_cases), encoding="utf-8")
    normalize_path.write_text(
        "".join(json.dumps(c, ensure_ascii=False) + "\n" for c in normalize_cases),
        encoding="utf-8",
    )
    print(f"{exif_path}: {len(exif_cases)} cases")
    print(f"{normalize_path}: {len(normalize_cases)} cases")
    print("EXIF keys:", ",".join(EXIF_KEYS))


if __name__ == "__main__":
    main()
