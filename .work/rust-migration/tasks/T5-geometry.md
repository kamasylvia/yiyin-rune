# T5 — 几何计算

## 背景

水印的版面全靠几个整数与浮点算式决定：背景多大、主图放哪、文字从底部怎么往上叠、阴影遮罩的圆角矩形在哪。这些算式散落在遗留的两个进程里。本任务把它们抽成 `yiyin-core` 的纯函数，供管线与 GUI 共用，并且必须与遗留**逐位一致**——包括浮点误差导致的取整差异。

遗留源码是行为依据，通读：

- `electron/src/modules/image-tool/index.ts`（行号对应当前文件，已含批量 harness 的插桩）：`init()` 的 `:101-145`、`genBgImg()` 里主图的定位 `:266-267`、`genMainImg()` 的 `:270-286`、`composite()` 的文字定位 `:358-391`、`genMainImgShadow()` 里 `rate` 的计算 `:501-505`、`clacBgImgSize()` 的 `:556-590`、`calcContentHeight()` 的 `:592-630`
- `web/modules/image-tool/index.ts` 的 `genMainImgShadow()`：画布尺寸 `:25`，遮罩矩形、圆角、模糊量 `:60-75`

T0b 的转储是现成的对照数据：`.work/rust-migration/golden-meta/<用例>/dump/<夹具>/geometry.json`，共 40 个用例、205 个夹具实例，每个用例目录下还有当次的 `effective-config.json`。目录不存在时本任务只能做单元测试。

其中几个用例是专门为几何计算里的边界造的，对照时逐一确认：

| 用例 | 固定的行为 |
|---|---|
| `shadow-0` | 阴影强度 0。内容高度那一步用 `shadow \|\| 0`，主图上下不留阴影空间（`sony_a7m4_square` 的主图 `top` 只有 14） |
| `margin-5` | 上下留白 5% 被阴影高度（主图高 × 6%）吞掉，几何与 `default` 完全相同 |
| `margin-6` | 留白 6% 刚好越过阴影高度，`sony_a7m4_square` 的主图 `top` 从 180 变成 201 |
| `shadow-off` | 阴影关，内容高度不看阴影 |
| `main-rate-50`、`margin-15` | 背景宽超过 10240，`rate` 小于 1 |
| `rate-1-1` | 1:1 的宽高比遇到方图，几何与 `default` 相同（两张方图夹具） |
| `landscape-portrait` | 横屏开关遇上竖图 |

## 目标

在 `crates/yiyin-core` 新增 `geom` 模块，全部是纯函数，不读盘、不开线程：

| 函数 | 对应遗留 | 产出 |
|---|---|---|
| `reset_size` | `init()` 里按宽高比与横屏开关换算（`:120-140`） | 重置后的宽、高 |
| `bg_size` | `clacBgImgSize()` | 背景宽、高。传入内容高度时走 `:565-568`，不传时走 `:569-574` |
| `content_height` | `calcContentHeight()` | 内容高度、主图上边距、文字底部间距 |
| `place_main` | `genBgImg()` 的 `:266-267` | 主图的 `left`、`top` |
| `place_texts` | `composite()` 的 `:358-391` | 每个文字图层的 `left`、`top`，顺序与图层顺序一致 |
| `mask_geometry` | 渲染进程的 `genMainImgShadow()`（`:25`、`:60-75`） | 遮罩画布宽高、`rate`、矩形位置与尺寸、圆角、模糊量 |

另加一个编排函数 `layout`：输入图片尺寸、选项、各文字图层尺寸，输出一份完整的 `Layout` 结构（背景、主图位置、各文字图层位置、内容高度、遮罩几何），字段名与 `geometry.json` 对齐。

`yiyin-cli` 加子命令 `layout`，作为评审人的独立对照入口，也是日后排查几何不一致时的调试入口：

```
yiyin-cli layout --geometry <黄金 geometry.json> --config <effective-config.json>
```

从 `geometry.json` 取主图尺寸（`input.orientedWidth`、`orientedHeight`；遗留的 `sizeInfo.w/h` 是转正之后的尺寸，方向已经处理过，`layout` 不用再转）与各文字图层的 `w`、`h`，从 `effective-config.json` 取 `options`，按管线顺序算出 `Layout`，以 JSON 写到标准输出（单行或缩进都行）。键名与 `geometry.json` 对齐：`reset`、`bg`、`contentHeight`、`main`、`texts`（每层的 `left`、`top`、`w`、`h`）、`mask`（`canvasWidth`、`canvasHeight`、`rate`、`rectX`、`rectY`、`rectWidth`、`rectHeight`、`cornerRadius`、`blur`；`overlayColor` 与 `averageBrightness` 不是几何，不用输出）。评审人会对黄金语料的 205 个夹具实例逐个运行并与转储比较（`tools/compare-geometry.py`），所以这个子命令要走与管线相同的代码路径，包括从 `effective-config.json` 构造 `Options`。

## 行为规格

1. **运算顺序照抄。** 全程用 `f64`，每一步的乘除先后与遗留代码相同。取整只在遗留取整的地方取整，用对应的 `ceil`、`floor`、`round`。这不是吹毛求疵：`Math.ceil(4024 * (6048 / 4024))` 在双精度下得到 6049 而不是 6048，差一个像素就会让整张背景错位。把这类例子写成单元测试。
2. `bg_rate` 的两个分量在遗留里经过一元加号转换（`:121`），字符串形式的数字也能用。Rust 版沿用 T3 的宽松数值转换。
3. `clacBgImgSize` 的 `height` 参数为假值时（0、`NaN`）走 `:486-490` 的分支。`bg_size` 用 `Option<u32>` 表达，`None` 对应假值分支。
4. `main_img_w_rate`、`shadow`、`radius`、`mini_top_bottom_margin` 都带「为假则取默认」的写法（`|| 90`、`|| 0`、`|| 6`、`|| 2.1`），照做。
5. `calcContentHeight` 里文字底部间距是 `bgHeight * 0.027`（`:596`），**不取整**，并且只加到最后一个文字图层的 `h` 上（`:627-629`）。所以最后一个图层的 `h` 可能是小数，下游的定位要用这个小数继续算，再在 `place_texts` 里取整。
6. 背景高度在管线里有两个值：先用图片高度估一个，算出内容高度后再重算。`layout` 要按这个顺序调两次 `bg_size`。
7. `rate`：背景宽超过 10240 时为 `10240 / bg.w`，否则为 1。遮罩矩形、圆角、模糊量都按 `rate` 缩放，取整方式照 `web/modules/image-tool/index.ts:60-75`：画布是 `floor(bg * rate)`；`contentOffsetX = ceil((canvas.width - main.w * rate) / 2) + 1`，`contentOffsetY = floor(main.top * rate)`；`rectX`、`rectY` 在偏移量为 0 时退回阴影模糊量；矩形宽高是 `floor(main * rate) - 2`；`blur` 与 `cornerRadius` 都是 `ceil(main.h * rate)` 乘百分比，可能是小数。
8. 坐标与尺寸是 `u32`；`rate`、文字底部间距、未取整的图层高度是 `f64`。
9. **转储里最后一个文字图层的 `h` 是加过底部间距之后的值。** 遗留在 `calcContentHeight()` 末尾才把间距加上去（`:627-629`），而转储在管线结束时做。所以以转储为输入时要分两步：先用第一次估出的背景高（`bg_size` 不传内容高度那一次）算出底部间距，从最后一层的 `h` 里减掉，得到测量高度，再喂给 `content_height`；算完之后把间距加回最后一层，供 `place_texts` 使用。例：`default` 用例的 `sony_a7m4_square`，第一次估出的背景高是 3334，底部间距是 90.018，转储里最后一层的 `h` 是 185.018，测量高度是 95；`contentH = ceil(120 + 95 + 3000 + 360.018) = 3576`，最后一层的 `top = round(3576 - 185.018) = 3391`，与转储一致。没有文字图层时不做这一步。

## 对照

在 `crates/yiyin-core/tests/geometry_parity.rs` 里写一个集成测试：

- 从 `.work/rust-migration/golden-meta/` 下所有用例的所有 `geometry.json` 读入。
- 以每个文件里的 `reset`、`bg`、`contentHeight`、`main`、`texts` 的 `left`/`top`/`w`/`h`、`mask` 的九个几何字段为对照，数值必须全等（误差不超过 0.01）。文字图层的 `w`、`h` 取转储值作为输入（它们由文本测量决定，是 T6 的事），最后一层的 `h` 按行为规格第 9 条先还原成测量高度。
- `effective-config.json` 里是当次的选项，读它构造 `Options`。
- 目录不存在时打印一行「跳过：无黄金语料」并让测试通过，保证 CI 上不红。
- 任何不等，打印用例编号、夹具名、字段名、期望值与实际值；全部相等时打印一行「比较了 N 个文件、M 个字段、0 差异」。评审人会看这一行，确认测试没有走跳过分支。

这个测试与实现都出自你手，所以评审人另走 `yiyin-cli layout` 做独立对照；两条路的输入约定相同（第 9 条）。

## 开工前的一件小事（T4 的遗留）

`cargo machete` 报 `yiyin-core` 的 `kamadak-exif` 是未使用的依赖，这是误报：这个包的库名是 `exif`（代码里写的是 `use exif::…`），machete 按包名 `kamadak_exif` 去搜，搜不到。在 `crates/yiyin-core/Cargo.toml` 里加上

```toml
[package.metadata.cargo-machete]
ignored = ["kamadak-exif"]
```

并在上面用注释写明原因。改完 `cargo machete` 应以退出码 0 结束。

## 硬约束

1. 只改 `crates/` 下的文件与 `.work/rust-migration/tasks/T5/`。不改遗留文件。
2. 不新增依赖。
3. `#![forbid(unsafe_code)]`、无生产 `.unwrap()` / `.expect()`、lint 豁免带 reason、公开项有 rustdoc 与 doctest、单文件 400 行以内。
4. 不要执行任何 git 提交或推送。

## 验收清单

1. `cargo nextest run --all-targets` 通过，几何对照测试要么全等，要么明确报告跳过原因。
2. `proptest` 覆盖：`reset_size` 对任意宽高与选项不 panic 且输出为正；`bg_size` 两次调用满足「第二次的高度不小于第一次」之类的不变量（先自己从遗留代码推两条不变量写进测试注释）；`content_height` 对 `text_heights` 为空与不为空两种情形的结果关系。
3. 单元测试至少包含：上面第 1 条的浮点例子；背景宽超过 10240 时 `rate` 小于 1；横屏开关遇上竖图。
4. clippy、fmt、deny、machete 干净；本模块分支覆盖率 ≥ 95%。
5. `git status --short` 中没有遗留文件被修改。
6. `yiyin-cli layout` 对黄金语料 205 个夹具实例的输出与转储全等（评审人用 `tools/compare-geometry.py` 实测）。

## 实施报告

`.work/rust-migration/tasks/T5/omp-report.md`：模块清单；每条行为规格的实现位置；对照测试结果（比较了多少个文件、多少个字段）；你发现的遗留算式里可疑但照搬的地方；没做的事。
