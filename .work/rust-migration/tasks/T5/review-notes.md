# T5 评审记录（几何计算）

> 评审人写的记录，与 omp 的实施报告 `omp-report.md` 并列。日志在 `../../runs/T5-geometry/review-run.log`。
> 评审日期：2026-12-17。结论：**通过**。omp 用了 46 分钟（01:41–02:27），报告完整。

## 1. 验收清单实测（评审脚本在当前源码上重跑）

| # | 条目 | 结果 | 证据 |
|---|---|---|---|
| 1 | `cargo nextest run --all-targets` 通过；几何对照全等 | 54/54；crate 内对照打印「比较了 205 个文件、5102 个字段、0 差异」 | `NEXTEST EXIT=0`；`GEOMETRY_PARITY_EXIT=0`（单跑 1 passed，耗时 8 秒，没有走跳过分支） |
| 2 | proptest 三条不变量 | 三条都在：`content_height_empty_and_nonempty_relation`、`bg_size_respects_height_and_main_width_invariants`、`reset_size_is_positive_and_landscape_output_is_wide` | `proptest_core.rs` |
| 3 | 单元测试覆盖浮点顺序、`rate` 小于 1、横屏遇竖图 | 在：`floating_point_order_matches_legacy`、`mask_geometry_branches_and_shadow_defaults`、`reset_size_bg_rate_and_truthiness_branches` 等 | `geometry_units.rs`（357 行） |
| 4 | 工程门槛 | 七项全过：`BUILD_LOCKED`、`NEXTEST`、`TEST_DOC`（62 个 doctest）、`CLIPPY`、`FMT`、`DENY`、`MACHETE`，退出码都是 0 | `cargo machete` 的误报已消（`crates/yiyin-core/Cargo.toml` 加了带原因注释的 `ignored`） |
| 4 | 本模块分支覆盖率 ≥ 95% | 100%（48/48）；工作区整体分支 97.98% | `cov-summary.py` |
| 5 | 没有遗留文件被修改 | 成立 | `PROTECTED_CHECK PASS（受保护文件 890 个）`；根 `Cargo.toml` 无差异 |
| 6 | 独立对照 205 个夹具实例 | 205/205 全等，`RESULT: PASS` | release 构建的 `yiyin-cli layout` + `tools/compare-geometry.py` |

P1 对照（`tools/p1-diff.sh`，日志在 `runs/T5-geometry/p1/`）：已移植的 8 个单元全过——`temp-rs` 468/468、`translate-rs` 36/36、`util-rs` 261/261、`calc-rs`（退出码 0）、`object-rs` 18/18、`common-rs` 472/472、`exif-format-rs` 474/474、`normalize-rs` 90/90。`date-rs` 是占位实现，见 §4。

行数上限：产品代码最长 125 行（`types.rs`），测试最长 357 行。生产代码没有 `.unwrap()` / `.expect()`，lint 豁免只有 `to_u32` 一处，带 reason。

## 2. omp 纠正了任务书的两处

1. **浮点例子写错了。** 任务书说 `Math.ceil(4024 * (6048 / 4024))` 在双精度下得 6049，实际是 6048（评审人用 Python 复核）。omp 换成同形态的 `4024 * (1009 / 4024) = 1009.0000000000001`：先除后乘再 `ceil` 得 1010，先乘后除得 1009。单元测试与 `bg_size` 的 `whRate` 路径都锁住了这个顺序。
2. **`clacBgImgSize()` 的无参调用走的是「指定高度」分支。** 遗留签名是 `clacBgImgSize(height = this.sizeInfo.h)`，默认参数是真值，所以第一次估背景高时 `resetHeight` 直接取原图高，不与重置后的高度比较。任务书第 3、6 条把它写成了「不传 → else 分支」，那是 `clacBgImgSize(0)` 的行为。黄金语料里没有「重置后的高度大于原图高度」的夹具（`rate-1-1` 只有两张方图），两种读法在 205 个实例上结果相同，无法区分；按遗留默认参数实现是对的。评审人的文字参考模型 `tools/text-reference.py` 里同一处也读错了，已改。

教训：给 omp 写「行为依据」时，带默认参数的函数要把无参调用归到哪条分支写明；浮点例子必须先跑一遍再写进任务书。

## 3. 评审人读源码确认的点

- `place_texts`：遗留 `composite()`（`electron/src/modules/image-tool/index.ts:362-374`）每层的 `top` 用上一层**已取整**的 `top` 减去本层 `h` 再取整，是累积取整。实现一致。只有当小数部分恰好是 0.5 时它才与「先累加再取整」不同，黄金语料碰不到。
- `layout`：第一次 `bg_size` 传 `Some(image_height)`，第二次传 `Some(content_height)`；`content_height` 不改输入，底部间距由 `layout` 加到最后一层。
- `bg_size`：`Some(0)` 与 `None` 都对应遗留参数为假值的分支，单元测试覆盖。
- `yiyin-cli layout`：从 `effective-config.json` 构造 `Options` 走的是 T3 的 `parse_config`，与管线同一条路。

## 4. 留给后面的事

- **遮罩矩形坐标的类型。** 任务书要求坐标为 `u32`，但遗留 `rectX = contentOffsetX || ctx.shadowBlur` 在偏移量为 0 时可以拿到小数的模糊量（`blur`、`cornerRadius` 都是 `ceil(main.h * rate)` 乘百分比，可能是小数）。实现把这个退回值截断成了 `u32`。黄金语料没有命中「偏移为 0 且模糊量为小数」的组合。T7 渲染遮罩时 `ctx.rect(rectX, rectY, …)` 接受小数，所以 **T7 任务书要把 `rect_x`、`rect_y` 改成 `f64`**，并在 `compare-geometry.py` 里补一个能区分两种取法的合成用例。
- **`rust/date-rs` 桥接 crate 还是占位实现。** `formatDate`（`electron/src/utils/date.ts`）在 T1 录了 224 条用例，桥接侧一直是 `unimplemented!`，`rust-anything diff` 必然 0/224。产品侧只在 EXIF 解析器里用它（`electron/src/modules/exiftool/index.ts:126`、`:222`，规则固定是 `yyyy/MM/dd hh:mm:ss`），这部分已由 T4 的 `yiyin-core::exif::date` 实现并经矩阵 174 张图验证。桥接侧的 224 条是通用输入（数字、非法字符串、`undefined`），要对齐就得实现 JS `Date` 的宽松解析，而蓝图 L8 已决定严格解析。所以 `tools/p1-diff.sh` 现在显式跳过它并打印原因，结论行改成「N/M 个已移植单元通过」，免得被当成回退。是否补齐留给用户决定（GOAL-STATE Q12）。`rust/index-rs`（`ExifTool` 构造与 `parse`）同样是占位，没有录用例，不参与对照。
- `layout` 里为了给最后一层加间距做了一次 `texts.to_vec()`；图层只有个位数，不碍事。T8 接入管线时如果嫌多余，可以改成不复制。
- 遮罩的像素绘制（`overlayColor`、`averageBrightness`）属 T7。

## 5. 过程记录

- omp 的报告写明了哪些验证是在最后一次改动之前跑的，以及之后只改了什么（测试函数改名）。评审脚本在当前源码上重跑了全部项目，数字与报告一致。
- omp 按任务书约定没有跑 release 构建与评审脚本，这两项由评审脚本补上。
- 评审人调用 `p1-diff.sh` 时把记录目录写成了相对路径，脚本在 `cd` 到仓库根之后把日志写到了仓库根的 `runs/` 下。已挪回 `runs/T5-geometry/p1/`，并让脚本先把记录目录转成绝对路径。
