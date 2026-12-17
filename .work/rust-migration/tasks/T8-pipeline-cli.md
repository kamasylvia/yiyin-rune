# T8 — 管线编排与无头 CLI

## 背景

T3 到 T7 把配置、字段模板、EXIF、几何、文本、渲染各步都做成了独立模块。本任务把它们按遗留的顺序串成一条管线，并提供一个无头 CLI。这个 CLI 有三个用途：与遗留黄金语料做整图对照、充当四个阶段的基准负载、给 PGO 采集 profile。

遗留的管线顺序在 `electron/src/modules/image-tool/index.ts` 的 `genWatermark()`（`:147-230`，其中 `:181-228` 是批量 harness 的转储插桩，不属于遗留逻辑）与 `genPreview()`（`:232-252`）。任务文件的契约与遗留 harness 相同，见 `scripts/legacy-batch/README.md` 与 `.work/rust-migration/tools/make-corpus.py` 里的 `write_job`。

## 目标

### `yiyin-core::pipeline`

1. `render_watermark(...)`：纯函数式编排，返回 `Rendered`。按遗留顺序执行，进度回调的里程碑值与遗留一致（1、10、20、30、50、60、70、90、100）：

   | 进度 | 步骤 |
   |---|---|
   | 1 | 初始化：转正后的宽高、重置宽高、EXIF |
   | 10 → 20 | 按图片高度估背景尺寸 |
   | 30 | 生成文字图层（排版与栅格） |
   | 50 | 准备主图 |
   | 60 | 算内容高度 |
   | 70 | 生成最终背景（纯色或模糊） |
   | 90 | 生成阴影遮罩 |
   | 100 | 合成 |

2. `Rendered` 至少包含：合成后的 RGB 图、与遗留 `geometry.json` 同形的 `Geometry`、每个文字图层（RGBA 图与几何）、遮罩图、解析出的 `Exif`。各层都要能单独取出，对照脚本要逐层比。
3. 取消：每一步之间检查取消标志，取消后返回 `Err(Error::Cancelled)`。遗留只在预览路径里检查，Rust 版两条路径都检查。
4. 预览：同一管线，编码质量固定 70，返回编码后的字节而不是写文件。

### 文件写入（放在 `yiyin-cli`，不进 core）

5. 输出文件名用 T3 的 `output_file_name`，目录里已有的文件名由调用方读出来传入。永不覆盖。
6. 编码并写入原图元数据（T7 的 `codec::metadata`）。先写临时文件再改名，避免中途失败留下半个文件。

### `yiyin-cli run`

```
yiyin-cli run --job <任务文件> --out <输出根目录> --fonts <内置字体目录> --logos <品牌图标目录> [--jobs 2]
```

- 任务文件契约与遗留 harness 相同：`config`（`options` 浅合并到默认值上；`tempFields`、`customTempFields`、`temps` 给了就整体替换）、`inputs`、`outDir`。`--out` 覆盖任务文件里的 `outDir`。
- 输出布局与遗留 harness 逐项对齐，对照脚本按同样的路径找文件：

```
<out>/
  output/<文件名>.jpg|webp
  dump/<输入文件名去扩展名>/
    geometry.json      # 与遗留 geometry.json 同形，键名、嵌套、数值类型都一致
    exif.json          # 14 个字段的 JSON；全空时写 null
    text_0.png ...     # 与 geometry.texts 顺序一致
    mask.png           # 合成时实际使用的遮罩（放大之后）
    composite.png      # 编码前的合成结果（遗留没有，供诊断）
  effective-config.json
  timing.json          # { "tasks": [...], "total": ... }
```

- 同名输入直接报错退出，不启动处理。
- 自定义字段的图片与用户字体：任务文件可给出 `fontMap`（字体名到字体文件路径）与 `staticDir`（自定义字段图片所在目录）。黄金语料用不到，但接口要留，GUI 会用。
- 并发默认 2，与遗留一致；结果与串行一致。

## 对照

对照脚本由评审人提供，已自检过：`.work/rust-migration/tools/compare-case.py`。你先用它对全部黄金用例自测，并把 JSON 结果留档：

```
uv run --with pillow --with numpy python3 .work/rust-migration/tools/compare-case.py --all --rust-root <你的输出根目录> --json <结果路径>
```

它逐用例比几何、Exif、文字图层、遮罩、主图区域、背景、合成结果、编码成品与成品里保留的元数据，输出每项是否达标。各层的标准见蓝图 §4.3；要点有三条：

- 几何层是精确比对，负责抓参数错误；像素层负责验证渲染结果。
- 背景与遮罩的像素层按块统计（均值加 99 分位），只看均值会漏掉局部错误。
- `blur-0` 用例是登记过的有意偏离（Rust 版把模糊量 0 当作不模糊），只有它的背景、合成、编码三层会被豁免；测光模式的字段级偏离同理。豁免表在 `.work/rust-migration/parity-allowlist.json`，脚本会单独列出豁免项，不要去改表。

通过标准即蓝图 §4.3 的全部层。几何与 Exif 必须全等（有意偏离走豁免表）。像素各层按容差。

达不到时最多 5 轮：先定位到具体层与具体用例，再修。每轮把定位结论与改动写进报告。5 轮后仍有差距就停下如实报告，附上未达标清单。

## 硬约束

1. 只改 `crates/` 下的文件与 `.work/rust-migration/tasks/T8/`。不改遗留文件，不改对照脚本（脚本有问题写进报告，由评审人修）。
2. `pipeline` 不做文件读写；字体、图标、输入图都由调用方解码后传入。
3. `#![forbid(unsafe_code)]`、无生产 `.unwrap()` / `.expect()`、lint 豁免带 reason、公开项有 rustdoc 与 doctest、单文件 400 行以内。
4. 不要执行任何 git 提交或推送。

## 验收清单

1. 全部黄金用例的对照结果在报告里有一张总表：用例、夹具数、各层达标数。未达标的逐条列出并定位。
2. 同一任务连跑两次，`output/` 与 `dump/` 下所有文件 SHA-256 全等。
3. `cargo nextest run --all-targets`、`cargo test --doc` 通过；clippy、fmt、deny、machete 干净。
4. 集成测试：用仓库里现成的小图（可自造 200×150 的 JPEG 写到临时目录）跑通整条管线，断言输出尺寸、文件命名、取消路径。
5. 本任务模块的分支覆盖率 ≥ 95%。
6. 基准负载（`.work/rust-migration/golden/jobs/bench.json`，`--jobs 2`）跑三次的 `timing.json` 数字进报告，评审人据此入账 `safe_rust`。
7. `git status --short` 中没有遗留文件被修改。

## 实施报告

`.work/rust-migration/tasks/T8/omp-report.md`：模块清单；对照总表；每轮自愈的定位与改动；有意偏离；三次基准数字；没做的事。
