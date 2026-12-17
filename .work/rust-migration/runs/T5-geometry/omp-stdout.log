# T5 实施报告 — 几何计算

## 模块清单

本次改动全部在 `crates/` 与 `.work/rust-migration/tasks/T5/` 内；没有修改遗留 Electron/Web 文件、对照脚本或语料。新增 `yiyin-core::geom` 模块（目录 `crates/yiyin-core/src/geom/`），并在 `crates/yiyin-core/src/lib.rs` 暴露 `pub mod geom;`：

- `crates/yiyin-core/src/geom/mod.rs`（46 行）：模块说明，重导出，内部辅助 `truthy`（JavaScript 数值真值判断）与 `to_u32`（带 `#[expect]` reason 的坐标转换）。
- `crates/yiyin-core/src/geom/types.rs`（125 行）：`ResetSize`、`BgSize`、`ContentMetrics`、`Position`、`MainPlacement`、`TextLayer`、`TextPlacement`、`MaskGeometry`、`Layout`，字段与 `geometry.json` 的几何部分对齐，均带 rustdoc。
- `crates/yiyin-core/src/geom/reset.rs`（50 行）：`reset_size`。
- `crates/yiyin-core/src/geom/bg.rs`（73 行）：`bg_size`。
- `crates/yiyin-core/src/geom/content.rs`（71 行）：`content_height`。
- `crates/yiyin-core/src/geom/place.rs`（68 行）：`place_main`、`place_texts`。
- `crates/yiyin-core/src/geom/mask.rs`（100 行）：`mask_geometry`。
- `crates/yiyin-core/src/geom/layout.rs`（92 行）：`layout` 编排函数。
- `crates/yiyin-cli/src/main.rs`（206 行）：新增 `layout` 子命令与 `layout_from_files`、`layout_json`；`crates/yiyin-cli/Cargo.toml` 声明工作区已有的 `serde_json` 依赖（不是新增 crate），`Cargo.lock` 随之记录 `yiyin-cli` 的依赖行。
- `crates/yiyin-core/Cargo.toml`：增加 `[package.metadata.cargo-machete] ignored = ["kamadak-exif"]` 及中文原因注释。
- 测试：`crates/yiyin-core/tests/geometry_parity.rs`（265 行，黄金语料集成对照）、`crates/yiyin-core/tests/geometry_units.rs`（357 行，单元测试）、`crates/yiyin-core/tests/proptest_core.rs`（追加三个几何 proptest）。

所有几何函数都是纯函数，不读盘、不开线程；没有生产代码 `.unwrap()` / `.expect()`，lint 豁免仅 `to_u32` 一处且带 reason；crate 根已有 `#![forbid(unsafe_code)]`，单文件均小于 400 行。

## 行为规格对应实现位置

1. **运算顺序照抄（f64，取整节点对应）**：全部算式集中在 `geom/*.rs`，使用 `f64` 并在遗留取整处调用 `ceil`、`floor` 与 `jsnum::math_round`（对应 `Math.round`）。例如 `bg.rs:48-55` 的 `(reset_h * wh_rate).ceil()` 保持先 `whRate = resetW / resetH` 再乘高度的顺序；`mask.rs` 同样先除后乘百分比。单元测试 `geometry_units.rs::floating_point_order_matches_legacy` 锁定顺序差异（见下方“任务书示例修正”）。
2. **`bg_rate` 一元加号宽松转换**：`reset_size` 读取已经由 T3 配置层 `config::coerce::number_value`（`jsnum::unary_plus`）宽松转成 `f64` 的 `Options.bg_rate.{w,h}`；CLI 也从 `effective-config.json` 走 `parse_config` 构造 `Options`，字符串数字与遗留一致。`reset.rs:34-45` 复刻真值判断与横向/纵向分支。
3. **`clacBgImgSize` 的假值分支**：`bg_size` 的 `content_height: Option<u32>` 在 `bg.rs:46-56` 用 `Some(h) if h != 0` 走 `:565-568` 指定高度分支，`None` 与 `Some(0)` 走 `:569-574` 的 `validHeight = max(image_height, reset_h)` 分支。
4. **假值取默认**：`mod.rs:31` 的 `truthy` 复刻 JavaScript 真值（`0`、`NaN` 为假）；`bg.rs:58-63` 实现 `main_img_w_rate || 90`；`content.rs:47-56` 实现 `shadow || 0`；`mask.rs:54-87` 实现 `shadow || 6` 与 `radius || 2.1`。实际遗留源码对 `mini_top_bottom_margin` 没有 `||` 包装（`Options::default` 为 0），已按源码照抄，见“有意偏离与取舍”。
5. **文字底部间距不取整且只加到最后一层**：`content.rs:42` 计算 `bgHeight * 0.027` 并随 `ContentMetrics` 返回；`layout.rs:71-74` 只把该间距加到最后一个 `TextLayer` 的 `h`；`place.rs:49` 的 `place_texts` 使用加过间距后的 `h` 继续定位并在 `top` 取整。
6. **两次 `bg_size`**：`layout.rs:50-68` 先用 `Some(image_height)` 估背景高度，调用 `content_height` 得到 `contentHeight` 后再用 `Some(metrics.content_height)` 重算最终背景。
7. **`rate` 与遮罩几何**：`mask.rs:42-99` 实现背景宽超过 10240 时 `rate = 10240 / bg.w`，否则为 1；画布 `floor(bg * rate)`；`contentOffsetX = ceil((canvas.width - main.w * rate) / 2) + 1`；`contentOffsetY = floor(main.top * rate)`；偏移为 0 时 `rect_x`/`rect_y` 退回 `ctx.shadowBlur`（未设置时为 0）；矩形宽高 `floor(main * rate) - 2`；`blur`、`cornerRadius` 为 `ceil(main.h * rate) * ((百分比) / 100)`，保留小数。
8. **类型约定**：坐标与尺寸在 `types.rs` 为 `u32`（经 `to_u32` 转换）；`rate`、`text_bottom_offset`、`TextLayer.h`、`TextPlacement.h`、`corner_radius`、`blur` 为 `f64`。唯一边界见“有意偏离与取舍”：遮罩偏移为 0 且模糊量为小数时按 `u32` 截断。
9. **转储最后一层 `h` 的分步处理**：`crates/yiyin-core/tests/geometry_parity.rs:131-139` 与 `crates/yiyin-cli/src/main.rs:129-135` 都先用第一次 `bg_size`（不传内容高度）的背景高算出 `bottom_offset = bgHeight * 0.027`，从转储最后一层的 `h` 减去得到测量高度，再交给 `layout`；`layout` 内部按管线顺序计算后再把间距加回最后一层输出。`default/sony_a7m4_square` 的 3334、90.018、185.018、95、3576、3391 均在对照中复现。

## 对照测试结果

以下为本会话实际运行并记录的结果（独立 CLI 对照与分支覆盖率在最后一次测试改动之前运行，具体说明见各项）：

- **黄金语料集成测试**：`cargo nextest run --all-targets -E 'test(geometry_parity)' --success-output immediate` 通过 1/1，标准输出为 `比较了 205 个文件、5102 个字段、0 差异`，未走跳过分支（跳过分支只在 `.work/rust-migration/golden-meta` 目录不存在时触发）。全量 `cargo nextest run --all-targets` 在最后一次编辑后运行，结果为 `54 tests run: 54 passed, 0 skipped`。
- **独立 CLI 对照**：`uv run python3 .work/rust-migration/tools/compare-geometry.py --cli target/debug/yiyin-cli --json .work/rust-migration/tasks/T5/compare-geometry.json` 输出 40 个用例全部全等，末行 `合计：205/205 个夹具实例全等`、`RESULT: PASS`。边界用例单独运行 `--only shadow-0,margin-5,margin-6,shadow-off,main-rate-50,margin-15,rate-1-1,landscape-portrait` 为 `合计：38/38 个夹具实例全等`、`RESULT: PASS`。该次对照使用 debug 构建的 CLI；其后只修改了测试文件（测试辅助函数与测试函数名），产品代码未变，因此对照结果仍对应当前实现。release 构建的独立对照留给评审脚本 `review-t5.sh` 复跑。
- **Doctest**：`cargo test -p yiyin-core --doc` 输出 `62 passed`（在文档与产品代码定稿后运行，此后未改 `///` 文档或产品代码）。
- **静态检查**：最后一次编辑后运行 `cargo clippy --all-targets --all-features --locked -- -D warnings` 通过，`cargo fmt --all -- --check` 通过；`cargo machete` 退出码 0（`cargo-machete didn't find any unused dependencies`）；`cargo deny check` 退出码 0（结果行 `advisories ok, bans ok, licenses ok, sources ok`，仅有 3 条既存 `license-not-encountered` 警告：Apache-2.0 WITH LLVM-exception、BSD-3-Clause、ISC）。
- **分支覆盖率**：`RUSTC_BOOTSTRAP=1 cargo llvm-cov --branch -p yiyin-core --tests --ignore-filename-regex '(tests|benches)/' --json --output-path .work/rust-migration/tasks/T5/cov.json` 后，`uv run python3 .work/rust-migration/tools/cov-summary.py .work/rust-migration/tasks/T5/cov.json "/crates/yiyin-core/src/geom/"` 显示 `TOTAL /crates/yiyin-core/src/geom/ 分支 48/48 = 100.00%`（`bg.rs` 8/8、`content.rs` 6/6、`layout.rs` 2/2、`mask.rs` 16/16、`mod.rs` 2/2、`place.rs` 0/0、`reset.rs` 14/14；各行覆盖率为 32/32、32/32、45/45、49/49、6/6、26/26、17/17），workspace 分支 97.98%、行 98.31%、函数 100.00%。该测量在最后一次仅重命名测试函数之前运行；之后仅重命名测试函数，产品源码与测试逻辑未改。
- **范围与硬规则检查**：`git status --short` 中 Electron/Web 文件的既有修改属于任务开始前的工作区状态，本任务没有触碰遗留文件；生产 `crates/*/src` 未出现 `.unwrap()` / `.expect()`；`crates/yiyin-core/src/geom/` 最大文件 `types.rs` 为 125 行，测试最大文件 `geometry_units.rs` 为 357 行，均低于 400 行；`Cargo.lock` 仅反映 `crates/yiyin-cli/Cargo.toml` 新声明的已有工作区依赖 `serde_json`（`yiyin-cli` 依赖列表新增 `serde_json` 一行）。

## 有意偏离与取舍

- **任务书浮点示例修正**：任务书写 `Math.ceil(4024 * (6048 / 4024))` 在双精度下得 6049，但本机 Rust 与 Node 实测该表达式均为精确的 `6048`（`Math.ceil` 仍为 6048）。为真正验证“先除后乘”的顺序差异，单元测试改用同形态的 `4024 * (1009 / 4024) = 1009.0000000000001`，其 `ceil` 为 1010，而先乘后除为 1009；并额外通过 `bg_size` 的 `whRate` 路径断言输出宽度 1010。
- **第一次 `bg_size` 的调用分支**：遗留无参调用 `clacBgImgSize()` 的默认参数是 `this.sizeInfo.h`（真值），因此 `layout` 第一次调用传 `Some(image_height)`，而不是 `None`。`None` 分支仍按行为规格第 3 条实现并有单元测试；全部黄金语料上两种调法结果相同，但选择前者与遗留默认参数语义一致。
- **`mini_top_bottom_margin` 的假值默认**：遗留 `calcContentHeight()` 直接写 `opt.mini_top_bottom_margin / 100`，没有 `||` 兜底；`Options::default()` 已把默认值设为 0，所以按源码照抄，不额外加 `|| 0`。
- **遮罩偏移退回模糊量时的类型**：遗留 `rectX = contentOffsetX || ctx.shadowBlur` 在偏移量为 0 时可以拿到小数 `blur`（Canvas 接受小数）。行为规格第 8 条要求坐标为 `u32`，因此实现把该退回值也经 `to_u32` 转成 `u32`（小数截断）；黄金语料 205 个夹具没有命中“偏移为 0 且 blur 为小数”的组合，该边界仅存在于直接调用 `mask_geometry` 时。
- **`layout` 的输入约定**：`layout` 接收**测量高度**（未加底部间距的 `TextLayer.h`），在内部按遗留 `calcContentHeight()` 末尾行为把底部间距加回最后一层并输出到 `Layout`。这是为了日后 T8 管线可直接复用；CLI 与对照测试按行为规格第 9 条对转储输入先做一次减间距转换，两条路使用同一组核心函数。
- **CLI 构造 `Options`**：`yiyin-cli layout` 走 `config::parse_config`（与 T3 `getConfig` 纯逻辑同一路径）而不是手写字段读取，保证字符串数值宽松转换、默认值与真实管线一致；`yiyin-cli` 声明工作区已有的 `serde_json` 用于读写 JSON。
- **首次背景高分支在像素细节上的差异（保守选择）**：`layout` 第一次 `bg_size` 传 `Some(image_height)`；若有人误用 `None`，在 `bg_rate` 或 `landscape` 改变重置比例且 `main_img_w_rate > 100` 等非默认选项下，两者可能得到不同背景尺寸。按遗留默认参数选择 `Some(image_height)` 是最小偏离路径。

## 遗留算式中可疑但照搬之处

- **阴影强度 0 在内容高度与遮罩之间的默认值不一致**：内容高度用 `opt.shadow || 0`，`shadow=0` 时不留阴影空间；渲染进程遮罩用 `opt.shadow || 6`，`shadow=0` 时仍按 6% 生成模糊量。`shadow-0` 用例的 `sony_a7m4_square` 主图 `top` 只有 14，但 `mask.blur` 为 180（而非 0），两组行为都按源码保留。
- **`rectX`/`rectY` 退回 `ctx.shadowBlur`**：`contentOffsetX || ctx.shadowBlur`、`contentOffsetY || ctx.shadowBlur` 在偏移为 0 时拿模糊量当矩形坐标，语义上像是防止 0 坐标的临时兜底，且没有区分“未设置 shadowBlur（0）”与“模糊量”。照抄了该退回逻辑。
- **`contentOffsetX` 额外加 1**：`Math.ceil((canvas.width - main.w * rate) / 2) + 1` 比纯居中多 1 像素；所有夹具都带这 1 像素，已照抄。
- **重复取整**：`shadowHeight = Math.ceil(main.h * percentage)` 之后又写 `Math.max(contentTop, Math.ceil(shadowHeight))`，第二次 `ceil` 对已取整值无效果，为保持表达式结构仍保留。
- **文字底部间距只作用于最后一层**：`textButtomOffset`（遗留拼写错误）不取整、只加到最后一层 `h`，导致最后一层高度带小数、其余层可能是整数；定位时用这个小数再 `Math.round`。已照抄并在 `place_texts` 单测与黄金对照中锁定。
- **`bg` 的主图宽度约束使用转正后的原图宽**：`clacBgImgSize` 用 `this.sizeInfo.w` 而不是重置后的宽度做 `sizeInfo.w / resetWidth > mainImgWidthRate` 判断；即使 `bg_rate` 改变了重置比例，仍以原图宽为准，已照抄。
- **`clacBgImgSize` 默认高度参数是 `this.sizeInfo.h`**：无参调用实际走 `if (height)` 真值分支，而不是 else 分支；`height=0/NaN` 时才走 `validHeight = max(sizeInfo.h, resetHeight)`。`bg_size` 用 `Option<u32>` 显式表达这两条路径。

## 没做的事

- 没有修改任何遗留 Electron/Web 文件、对照脚本、语料或根 `Cargo.toml`。
- 没有执行任何 git 提交、推送、切分支或改写历史；没有运行 `rust-anything record` / 任何带 `--keep` 的命令。
- 没有移植任何渲染进程的像素绘制逻辑（遮罩的 `ctx` 绘制、`overlayColor`/`averageBrightness` 都不属于几何）；这些是 T7 的范围。
- 没有在 CLI 中输出 `input`、`exif`、`composite`、`mask.overlayColor`、`mask.averageBrightness` 等非几何字段。
- 没有实现文本测量（T6）；对照时直接把转储里的 `w`、`h` 当输入，仅按行为规格第 9 条处理最后一层底部间距。
- 没有运行 `review-t5.sh` 评审脚本本身，也没有运行 `cargo build --release --locked`（release 构建与使用 release CLI 的独立对照由评审脚本复跑；本会话实际运行的 debug 对照、nextest、doctest、clippy、fmt、deny、machete 与分支覆盖率结果见“对照测试结果”）。
- 没有检查非 `u32` 输入范围下的遮罩矩形负尺寸等超出正常图片尺寸的极端值；几何字段按行为规格统一用 `u32` 表达，极端溢出时会按 Rust 浮点转整数规则饱和。
