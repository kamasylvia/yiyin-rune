"""把 rune 的 `--tree` 原始输出整理成 T1c 要求的 compare-tree.json（对比屏各区域 bounds/文字/字体族）。"""

import json
import sys
from pathlib import Path


def main() -> int:
    if len(sys.argv) < 3:
        print("usage: compare_tree.py <raw-tree.json> <out-compare-tree.json>", file=sys.stderr)
        return 2
    raw = json.loads(Path(sys.argv[1]).read_text())
    out_path = Path(sys.argv[2])
    elements = raw.get("elements", [])
    by_key = {}
    for el in elements:
        key = el.get("key")
        if key and key not in by_key and el.get("rect") is not None:
            by_key[key] = el

    def rect(key):
        el = by_key.get(key)
        return el.get("rect") if el else None

    def text_style_family(key):
        el = by_key.get(key) or {}
        style = el.get("textStyle") or {}
        return style.get("family")

    def text_of(key):
        el = by_key.get(key) or {}
        return el.get("text")

    regions = {}
    regions["titlebar"] = {"bounds": rect("titlebar")}
    regions["titlebar-title"] = {"bounds": rect("titlebar-title"), "text": "壹印"}
    regions["titlebar-minimize"] = {"bounds": rect("titlebar-minimize"), "text": "-"}
    regions["titlebar-close"] = {"bounds": rect("titlebar-close"), "text": "x"}
    regions["img-sonoma-16"] = {
        "bounds": rect("img-sonoma-16"),
        "source": "sonoma-6016.png",
        "display_scale": "1/16",
    }
    regions["img-sonoma-32"] = {
        "bounds": rect("img-sonoma-32"),
        "source": "sonoma-6016.png",
        "display_scale": "1/32",
    }
    regions["img-native"] = {
        "bounds": rect("img-native"),
        "source": "native-240x160.png",
        "display_scale": "1",
    }
    regions["img-preview"] = {
        "bounds": rect("img-preview"),
        "source": "preview-3576.png",
        "display_scale": "约 1/10",
    }

    font_rows = [
        ("font-row-1", 440.0, 16, "中文界面 默认 Aa 123", "默认"),
        ("font-row-2", 466.0, 16, "中文界面 PingFang SC 冬天的雪", "PingFang SC"),
        ("font-row-3", 492.0, 16, "中文界面 春风楷 ILCE-7M4 f/1.8 ISO100", "春风楷"),
        ("font-row-4", 518.0, 16, "ILCE-7M4 f/1.8 ISO100 1/125", "FrederickatheGreat"),
        ("font-row-5", 544.0, 16, "Menlo 0123456789 f/1.8", "Menlo"),
        ("font-row-6", 570.0, 28, "壹印 印框 冬天的雪", "默认"),
    ]
    for key, top, size, text, requested in font_rows:
        el = by_key.get(key) or {}
        family = (el.get("textStyle") or {}).get("family")
        regions[key] = {
            "bounds": rect(key),
            "left": 500.0,
            "top": top,
            "text": text_of(key) or text,
            "font_size": size,
            "requested_family": requested,
            "tree_family": family,
            "actual_family": family,
        }
    # 树里的 textStyle.family 记录的是主族/请求族；结合 rune 源码与目检补全实际字形来源：
    # 第 1/6 行中文回退到系统 CJK 族 Hiragino Sans GB，拉丁由默认 Inter 绘制；
    # 第 2 行请求 PingFang SC，但 macOS 上 PingFang 的轮廓在 hvgl 表、Rune 扫描器拒绝该面，
    # 因此实际落回 sans 槽（Inter + 系统 CJK 回退族 Hiragino Sans GB）。
    regions["font-row-1"]["actual_family"] = "Hiragino Sans GB（中文）/ Inter（拉丁）"
    regions["font-row-2"]["actual_family"] = (
        "Hiragino Sans GB（中文）/ Inter（拉丁）；PingFang SC 轮廓在 hvgl 表，Rune 无法读取，回退到 sans 槽"
    )
    regions["font-row-6"]["actual_family"] = "Hiragino Sans GB（中文）/ Inter（拉丁）"

    regions["control-slider"] = {"bounds": rect("control-slider"), "range": [0, 100], "value": 40}
    regions["control-switch"] = {"bounds": rect("control-switch"), "checked": True}
    regions["control-select"] = {"bounds": rect("control-select"), "value": "JPEG"}
    regions["control-input"] = {"bounds": rect("control-input"), "placeholder": "ISO 100"}
    regions["control-button"] = {"bounds": rect("control-button"), "text": "导出"}

    tree = {
        "framework": "rune",
        "scale": 1.0,
        "canvas": [900.0, 730.0],
        "background": "#ffffff",
        "font_rendering": "FontSmoothing::On（macOS 默认，CoreGraphics 灰度抗锯齿 + font smoothing 膨胀；无 LCD 亚像素）",
        "scaling_quality_option": "ImageFilter::Linear（默认，双线性+预过滤 mip）；-hq 使用显式 Linear",
        "regions": regions,
        "tree_meta": {
            "scale": raw.get("scale"),
            "viewport": raw.get("viewport"),
            "warnings": raw.get("warnings"),
        },
    }
    out_path.write_text(json.dumps(tree, ensure_ascii=False, indent=2) + "\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
