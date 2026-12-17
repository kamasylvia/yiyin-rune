#!/usr/bin/env python3
"""汇总逐夹具对照留下的 ``compare.json``，给评审一张总表。

用法::

    uv run python3 compare-summary.py text <运行记录目录>
    uv run python3 compare-summary.py steps <运行记录目录>

两种模式分别对应 ``compare-text-layers.py``（读 ``<目录>/rust/*/*/compare.json``）与
``compare-render-steps.py``（读同样位置的文件）。退出码恒为 0，是否达标由评审人看数字；
一个结果都没找到时明确报出来，不输出空表。
"""

from __future__ import annotations

import json
import sys
from pathlib import Path


def load(root: Path, layers_type: type) -> tuple[list[dict], list[Path]]:
    """读 ``rust/*/*/compare.json``，只收 ``layers`` 形状相符的（文字对照是列表，渲染各层对照是字典）。"""
    results: list[dict] = []
    dirs: list[Path] = []
    for path in sorted(Path(root).glob("rust/*/*/compare.json")):
        result = json.loads(path.read_text(encoding="utf-8"))
        if isinstance(result.get("layers"), layers_type):
            results.append(result)
            dirs.append(path.parent)
    return results, dirs


def text(root: Path) -> None:
    results, dirs = load(root, list)
    if not results:
        print(f"{root} 下没有 rust/*/*/compare.json")
        return
    layers = [layer for result in results for layer in result["layers"]]
    segments = [seg for layer in layers for seg in layer["segments"]["rows"]]
    seg_total = sum(layer["segments"]["count"] for layer in layers)
    seg_exact = sum(layer["segments"]["exact"] for layer in layers)
    print(f"夹具 {sum(1 for r in results if r['passed'])}/{len(results)} 通过；图层 {len(layers)} 层，"
          f"其中 {sum(1 for l in layers if l['layer_ok'])} 层达标、{sum(1 for l in layers if l['layer_exact'])} 层尺寸全等")
    print(f"分段 {seg_exact}/{seg_total} 全等（{100.0 * seg_exact / max(seg_total, 1):.2f}%）；"
          f"最小 IoU {min((l['iou'] for l in layers), default=1):.4f}；最大 MAD {max((l['mad'] for l in layers), default=0):.2f}；"
          f"分段最大 xy 偏差 {max((s['d_x'] for s in segments), default=0) + max((s['d_y'] for s in segments), default=0):.4f}")
    failing = [(layer, owner) for result, owner in zip(results, dirs) for layer in result["layers"] if not layer["layer_ok"]]
    for layer, owner in sorted(failing, key=lambda item: (item[0]["iou"], -item[0]["mad"]))[:5]:
        print(f"  未达标 {owner.relative_to(root)} 第 {layer['layer']} 层："
              f"IoU {layer['iou']:.4f} MAD {layer['mad']:.2f} 尺寸 {layer['golden_wh']} 对 {layer['rust_wh']}")
    # 带类别（T6c 起由 compare-text-layers.py 标注）的结果再按类别给一行：每类的容差不同，总表会掩盖某一类的回退。
    # 登记了已知偏差、不计入判定的层（exempt）不进类别统计，单列一行。
    kinds: dict[str, list[dict]] = {}
    exempt: list[dict] = []
    for layer in layers:
        if layer.get("exempt"):
            exempt.append(layer)
        elif "kind" in layer:
            kinds.setdefault(layer["kind"], []).append(layer)
    for kind, rows in sorted(kinds.items()):
        exact = sum(1 for l in rows if l["mad"] == 0)
        line = (f"  [{kind}] {len(rows)} 层：{sum(1 for l in rows if l['layer_ok'])} 层达标，{exact} 层逐像素全同；"
                f"最小 IoU {min(l['iou'] for l in rows):.4f}；最大 MAD {max(l['mad'] for l in rows):.3f}"
                f"（按非零面积归一 {max(l.get('mad_nonzero', l['mad']) for l in rows):.3f}）")
        # 混合层按分区判定，整层的数字只是参考，达不达标要看两个区各自的数字。
        graded = [l for l in rows if l.get("regions")]
        if kind == "mixed" and graded:
            line += ("；分区：图标区最小 IoU "
                     f"{min(l['regions']['icon']['iou'] for l in graded):.4f}、最大 MAD {max(l['regions']['icon']['mad'] for l in graded):.3f}；"
                     f"文字区最小 IoU {min(l['regions']['text']['iou'] for l in graded):.4f}、"
                     f"最大 MAD {max(l['regions']['text']['mad'] for l in graded):.3f}")
        if all("rgb" in l for l in rows):
            line += (f"；颜色预乘 MAD 最大 {max(l['rgb']['rgb_mad'] for l in rows):.3f}，"
                     f"两侧都不透明处最大差 {max(l['rgb']['rgb_opaque_max'] for l in rows)}")
        print(line)
    if exempt:
        print(f"  [known] {len(exempt)} 层：登记了已知偏差，不计入判定；{sum(1 for l in exempt if l['layer_ok'])} 层没崩"
              f"（整层交并比达到要求值），最低交并比 {min(l['iou'] for l in exempt):.4f}")


def steps(root: Path) -> None:
    results, dirs = load(root, dict)
    if not results:
        print(f"{root} 下没有 rust/*/*/compare.json")
        return
    tally: dict[str, list[int]] = {}
    failures = []
    for result, owner in zip(results, dirs):
        for name, item in result["layers"].items():
            tally.setdefault(name, [0, 0])
            tally[name][1] += 1
            tally[name][0] += int(bool(item.get("ok")))
            if not item.get("ok"):
                detail = {k: v for k, v in item.items() if k != "ok"}
                failures.append(f"  {owner.relative_to(root)} / {name}: {detail}")
    print(f"夹具 {sum(1 for r in results if r['passed'])}/{len(results)} 全层达标")
    for name, (ok, total) in sorted(tally.items()):
        print(f"  {name:14s} {ok}/{total} 达标")
    for line in failures[:25]:
        print(line)
    if len(failures) > 25:
        print(f"  ……另有 {len(failures) - 25} 处")


def main() -> int:
    if len(sys.argv) != 3 or sys.argv[1] not in ("text", "steps"):
        print(__doc__, file=sys.stderr)
        return 2
    {"text": text, "steps": steps}[sys.argv[1]](Path(sys.argv[2]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
