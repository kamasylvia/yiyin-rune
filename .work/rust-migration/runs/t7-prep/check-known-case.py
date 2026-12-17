"""用 T6b 版 CLI 的真实输出验证 compare-case.py 读登记表的行为（T8 工具的事前检查）。

对两个带登记偏差的夹具（font-fredericka、font-chunfeng 的 dji_fc3582_small_dark3）各搭一棵与 Rust 输出同形的目录树：
成品、遮罩、文字图层都链接黄金（所以像素层必然全同），只有 geometry.json 的 texts 换成 yiyin-cli text-geometry 的输出。
分别不带登记表、带 tasks/T6b/known-deviations.json 各跑一次 compare-case.py。

    uv run --with pillow --with numpy python3 runs/t7-prep/check-known-case.py
"""

from __future__ import annotations

import importlib.util
import json
import subprocess
import sys
from pathlib import Path

MIGRATION = Path(__file__).resolve().parents[2]
REPO = MIGRATION.parents[1]
GOLDEN = MIGRATION / "golden"
FIXTURE = "dji_fc3582_small_dark3"


def main() -> int:
    spec = importlib.util.spec_from_file_location("selftest_compare", MIGRATION / "tools/selftest-compare.py")
    selftest = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(selftest)
    root = Path("/tmp/yiyin-known-case-check")
    for case in ("font-fredericka", "font-chunfeng"):
        rust_case = root / case
        selftest.link_tree(GOLDEN / case, rust_case)
        dump = rust_case / "dump" / FIXTURE
        geometry = json.loads((dump / "geometry.json").read_text(encoding="utf-8"))
        cli = subprocess.run(
            [str(REPO / "target/release/yiyin-cli"), "text-geometry",
             "--geometry", str(GOLDEN / case / "dump" / FIXTURE / "geometry.json"),
             "--config", str(MIGRATION / "golden-meta" / case / "effective-config.json"),
             "--exif", str(GOLDEN / case / "dump" / FIXTURE / "exif.json"),
             "--font-dir", str(REPO / "web/assets/font"), "--logo-dir", str(REPO / "web/public/logo")],
            capture_output=True, text=True, check=True)
        geometry["texts"] = json.loads(cli.stdout)["texts"]
        (dump / "geometry.json").write_text(json.dumps(geometry, ensure_ascii=False), encoding="utf-8")
        for label, extra in (("不带登记表", ["--known", "/nonexistent-registry.json"]), ("带登记表", [])):
            report = root / f"{case}.json"
            proc = subprocess.run(
                [sys.executable, str(MIGRATION / "tools/compare-case.py"), str(GOLDEN / case), str(rust_case),
                 "--json", str(report), *extra],
                capture_output=True, text=True)
            summary = json.loads(report.read_text(encoding="utf-8"))[0]
            item = next(entry for entry in summary["results"] if entry["fixture"] == FIXTURE)
            geometry_layer = item["layers"]["geometry"]
            print(f"{case} {label}: 退出码 {proc.returncode}，用例达标 {summary['passed']}；夹具 geometry ok={geometry_layer['ok']} "
                  f"issues={len(geometry_layer.get('issues', []))} texts_exact={geometry_layer['texts_exact_ratio']:.3f} "
                  f"segments_exact={geometry_layer['segments_exact_ratio']:.3f}；text ok={item['layers']['text']['ok']} "
                  f"known_layers={item['layers']['text'].get('known_layers')}；豁免 {[entry['key'] for entry in summary['allowlisted']]}")
            if not geometry_layer["ok"]:
                for issue in geometry_layer.get("issues", []):
                    print("    ", json.dumps(issue, ensure_ascii=False)[:200])
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
