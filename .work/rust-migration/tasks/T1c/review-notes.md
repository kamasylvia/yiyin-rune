# T1c 评审记录：gpui 可行性探针与对比屏

评审时间：2026-12-18 04:40 到 05:50。评审人：ZCode。任务书 `tasks/T1c-gpui-feasibility-probe.md`，omp 的报告 `probes/gpui-probe/REPORT.md`（与 `tasks/T1c/omp-report.md` 相同，164 行）。

## 结论

**有条件通过。** 探针的两项目的都达到了：M1 到 M10 在 gpui 上有了可比的实测，两个框架的对比屏都出来了，范围干净，报告如实。验收清单八条里七条成立；**第 2 条不成立：gpui 的 release 构建没有做完**（omp 跑满 240 分钟被时限掐断，当时还在编 `gpui 0.3.0`；盘上没有 `target/release/gpui-probe`）。debug 构建成功，debug 侧的数字齐全。缺的 release 数字不阻塞 GUI 选型的方向判断（见下面的打分），单列成待补量项。

GUI 选型本身不在本记录里定：按 `PLAN.md` §6 的七条标准打分在后半部分，交用户定。

## omp 的运行情况

- 00:13 派遣，04:13 结束。`omp-stderr.log`：`--max-time reached before the run ended; unfinished holding jobs were cancelled`，退出码 1。第 1 次尝试，没有 401 重派。
- 报告 04:05 写完；会话的 `changes.jsonl` 共 33 条，最后一条源码改动在 03:00:30（`images.rs`，修 BGRA 字节序），之后只有三次 `REPORT.md` 的改动和一次拷贝。盘上的 debug 二进制是 03:10 的，晚于最后一次源码改动，所以它对应的是最终源码。
- omp 如实报告了一处范围偏差：有一条后台命令漏了进探针目录，在仓库根跑了一次增量 `cargo build`（00:57，`target/debug/yiyin-cli` 的时间对得上），只编了既有的 `yiyin-cli`，没有改根 workspace 的任何文件。评审人核对：根 `Cargo.toml` 与 `Cargo.lock` 与派遣前逐字节相同，`crates/` 下 93 个文件逐个相同。

## 改动范围

`tools/review-t1c.sh` 在当前盘面上重跑，22 项全部通过（`runs/t1c-review/review-run.log`）：

- 根 `Cargo.toml`、根 `Cargo.lock` 没变；`crates/` 的 93 个文件没变。
- rune 探针：`Cargo.lock` 里 rune 家族只有 `ef68f8bd65015466e4592123b2da3eae6c025ef7` 一个 rev；T1b 留在 `probes/rune-probe/out/` 的 14 个证据文件原样都在。
- gpui 探针：`gpui`、`gpui_platform` 锁在 0.3.0，`gpui-kit` 锁在 1.0.0，来源都是 crates.io；`cargo metadata --no-deps` 的 `workspace_root` 是探针自己；`cargo metadata` 数出 853 个包（同口径 rune 探针是 119 个）。
- 证据文件齐全；两个入口（`gpui-probe/src/main.rs`、`rune-probe/src/bin/compare.rs`）都有 `#![forbid(unsafe_code)]`；两个探针的 `src` 下没有超过 600 行的 `.rs`（最长 `harness.rs` 571 行）。
- git 状态里探针目录之外的改动是 T0 遗留插桩的 13 个文件，派遣前后没变。

会话的 33 条改动（`runs/t6c2-review/list-changes.py` 读 `changes.jsonl`）逐条看过：全在 `probes/gpui-probe/` 下，加上 rune 探针的两个新文件 `src/bin/compare.rs`、`scripts/compare_tree.py`（整理元素树的辅助脚本，在任务书允许的目录内），以及报告副本。rune 探针已有的 `main.rs`、`titlebar.rs`、`ui.rs`、`Cargo.toml`、`Cargo.lock` 一条改动都没有。

## 验收清单八条

| # | 要求 | 结果 | 依据 |
|---|---|---|---|
| 1 | 三个包的版本与来源、探针自成 workspace 根、根锁不变、rune 的 rev 不变 | 成立 | 核对脚本第 1、4、5 节 |
| 2 | release 与 debug 构建都成功；冷编译、增量、`target` 体积、依赖数、二进制体积与 T1b 并排 | **不成立（一半）** | debug 成功；**release 没做完**。debug 冷编译约 17 分 02 秒（依赖 11 分 07 秒加修错后 5 分 55 秒），改一行的 debug 增量 5 分 55 秒到 10 分 06 秒，`target/debug` 实测 3.6 GB，debug 二进制 141,775,624 字节（约 135 MiB），853 个包。T1b 的 rune：依赖 118 个、`target` 830 MB、二进制约 46 MiB、冷编译约 7 分 43 秒、增量 1 分 40 秒到 4 分 34 秒 |
| 3 | `out/` 下有默认与深色快照、元素树、输入脚本执行后的元素树 | 成立 | 13 个文件，`default.png`、`dark.png`、`overlays.png` 都是 900×730 |
| 4 | 元素树里找得到标题栏按钮、输入框的值、带 alpha 的颜色 | 成立 | `tree.json` 有 `titlebar-minimize`、`titlebar-close`、`probe-color-value`（`#3a90dfbf`，`alpha=0.75`）；`tree-after-input.json` 有 `Hello 123 中文输入` 与 `已提交`；`tree-after-script.json` 有拖入的两个路径与对话框选中的三个路径 |
| 5 | M1 到 M10 每项有明确结论与证据位置 | 成立 | 报告 §4 的表逐项有结论；M1 如实写了 release 未完成，M3、M6、M7、M8 的真实窗口部分列为待人工验证并给了步骤（§10） |
| 6 | 两个探针的对比屏文件齐全；bounds 与规格相差不超过 1 像素 | 成立 | 两份 `compare-tree.json` 逐项核过：四张图、六行字、五个控件的横坐标与宽度、标题栏按钮都与规格相同。rune 的控件高度与 gpui 不同（开关 36×16 对 60×32 等），规格没有给高度 |
| 7 | 进程启动到第一张图的耗时；第一次渲染中文有没有多秒停顿 | 成立 | `out/timing.json`：到第一张 PNG 3608 毫秒（无头初始化 3050、开窗 3323、截图 282），含中文的第一帧 3 毫秒，没有撞上按名激活 PingFang 的等待 |
| 8 | `git status --short` 里只有探针目录下的新增或改动属于本任务 | 成立 | 见「改动范围」 |

## 评审人独立做的量化对比

omp 的目检结论是文字性的。下面两组数字是评审人用脚本算的，脚本都在 `runs/t1c-review/`，只读。

### 缩放后的清晰度（`scaling-metrics.py`）

把两个框架的 `compare-1x.png` 里的四个图片区域，与「素材用 Lanczos 缩到同样尺寸」的参照比。算的过程中查出一件 omp 报告没有点明的事：**素材 `sonoma-6016.png` 与 `native-240x160.png` 带 Display P3 的 ICC 配置，rune 的解码器按它做了色彩管理，gpui 原样画了像素值**。1:1 的区域上这一点最清楚：gpui 与源文件逐像素相同；rune 与源文件差 24.89 dB，与「转到 sRGB 之后」的参照差 66.84 dB，整数位移与半像素偏移都解释不了（`native-diff.py`：逐通道平均差与分位数、九种整数平移、三种半像素模拟、相位相关估出的位移是 0）。所以比较缩放质量时，要各比各的参照：

| 区域 | gpui：对「原值」参照 | rune：对「sRGB」参照 | gpui 锐度比 | rune 锐度比 |
|---|---:|---:|---:|---:|
| sonoma 缩到 1/16 | 43.33 dB | 42.04 dB | 1.374 | 1.473 |
| sonoma 缩到 1/32 | 40.22 dB | 37.35 dB | 1.167 | 1.235 |
| 原尺寸 240×160 | 完全相同（对「sRGB」参照 24.89 dB） | 66.84 dB（对「原值」参照 24.89 dB） | 1.000 | 0.996 |
| 成品缩到约 1/10（素材本身是 sRGB） | 36.68 dB | 36.68 dB（两个框架之间 93 dB，几乎相同） | 1.041 | 1.041 |

读法：两边的缩放质量是同一档，都和 Lanczos 参照差在 37 到 43 dB 之间；锐度比都大于 1，说明都比 Lanczos 多一点高频成分（轻微的锯齿或锐化）。真正的差别在色彩管理：对照片应用来说，rune 把 Display P3 的图转对了好一些；gpui 这条路径不做转换。yiyin-core 本来就先把图转到 sRGB 再交给界面，所以两种框架都能工作，但 gpui 在广色域屏上怎么给表面定色彩空间，要在真实窗口里另验。

### 六行字体（`text-rows-metrics.py`）

- 彩边占比两边都是 0.0%：都是灰阶抗锯齿，没有 LCD 亚像素，与报告一致。
- 第 3、4、5 行（春风楷、Fredericka the Great、Menlo，两边加载的是同一批字体文件）的着墨宽度逐像素相同：350、213、211。说明两边用同一个字体文件时排版结果一样。
- 第 2 行请求 `PingFang SC`：gpui 用的是 PingFang，rune 画不了 PingFang（轮廓在 `hvgl` 表），落回 Hiragino Sans GB，两边着墨宽度恰好都是 233。

## 目检

识图按 AGENTS §9 的链路走。第一级 GLM-Image-MCP 两次 30 秒超时，降到第二级 pi 直读。对比图由 `make-vision-sheets.py` 拼在 `runs/t1c-review/sheets/`。

- **gpui 的浅色快照 `default.png`（pi 读图）**：标题栏「阴音 gpui 能力探针」，右上角 `-` 与 `x`；没有乱码、方块或缺字；逐条读出了左列右列的中文文案（「必打通的控件都在这里」「输入 ASCII 或中文，然后回车」「颜色 ColorPicker」「ColorPicker 当前颜色: #3a90dfbf (alpha=0.75)」「滑块值: 40」「开关 Switch」「基础设置 Accordion」「把文件拖到这里」「打开文件（多选）」等）；手写体那一行「ILCE-7M4 f/1.8 ISO100 春风楷」清晰可读；控件与取值都对。读图指出一处遮挡：tooltip 浮框盖住了中间一个按钮。查了源码，是探针把 `Tooltip::new(...).build` 出来的元素直接摆在了那个位置（`probe_view.rs` 第 398、474 行），属于探针的摆法，不是框架的缺陷。
- 标题里的「阴音」：两个探针（T1b 的 rune 与 T1c 的 gpui）的源码里写的都是「阴音」（`probe_view.rs` 第 229 行、`rune-probe/src/main.rs` 第 137 行），是 omp 把「壹印」打错了。对比屏的标题是「壹印」，没错。探针标题的笔误不影响结论，记在这里，留给后面的 omp 任务顺手改。
- 字体行对比图 `fonts.jpg`（gpui 与 rune 各六行，放大三倍）：见本节末尾的补记。
- 没有目检的：`dark.png`、`overlays.png`、两张缩放细节图 `scaling-1of16.jpg` 与 `scaling-1of32.jpg` 没有走读图（每张要五六分钟，缩放已有上面的客观指标）。这一项如实记为未做。

## omp 的报告与评审人实测的出入

都很小，如实记：

- debug 二进制的体积，报告写 141,775,224 字节，盘上是 141,775,624，差 400 字节。报告的数应当取自更早一次构建。
- `target/debug` 报告写 3.7 GB，`du -sh` 实测 3.6 GB；`target/release` 留下 1.5 GB 的半成品，探针的 `target` 合计 5.0 GB。
- 「debug 最终构建 0 警告」没有复核（要重新链接一次，十分钟量级）。
- rune 对比屏二进制 48,028,032 字节，与报告一致。

## 按 `PLAN.md` §6 的七条标准打分

用户 2026-12-18 03:2x 定的口径：稳定性与三个平台的成熟度排在无头能力之前，要的是交互体验一致、流畅、不卡顿、不崩溃。

**用户的决定（2026-12-18 06:0x）：用 rune。** 原话：「用 rune，因为 lap-rune 项目已经决定用 rune 了。同时 lap-rune 计划将来引入本项目核心，因此两仓都用 rune。」下面的打分与评审人的建议留作记录；与 rune 有关、要带进 T9 的事项整理在 `PLAN.md` §6。

| 标准 | gpui 0.3.0 加 gpui-kit 1.0.0 | rune（T1b 的 rev `ef68f8bd…`） |
|---|---|---|
| ① 三平台有长期出货的产品 | Zed 用它在 macOS、Windows、Linux 出货多年。独立成库的 0.3.0 才发布九天（2026-12-09），gpui-kit 1.0.0 才五天 | 2026-10-22 建仓，两个月，无 release、无 tag，不知道有没有出货的产品；README 写明不接受 PR |
| ② 无头快照、元素树、输入脚本 | 都有；拖放事件与文件对话框的结果都能在测试里注入与替换。短板：a11y 树没有 bounds（要 debug 构建加逐个 `debug_selector`），静态文字不在 a11y 树里（要自己挂 role 与 aria） | `--tree` 一次给全（rect、key、text、textStyle），脚本有 tap、type、drop_files、file-dialog |
| ③ 中文显示与输入法 | 走系统文字系统：默认 SF Pro，中文回退到 PingFang；请求 `PingFang SC` 能画。真实输入法待人工验证 | 自带文字栈：拉丁用 Inter，中文回退到 Hiragino Sans GB；**画不了 PingFang**。真实输入法待人工验证 |
| ④ 大图的显示路径 | 1:1 逐像素相同；缩到 1/16 对 Lanczos 43.3 dB、1/32 是 40.2 dB；**不做色彩管理**；没有缩放质量选项；Metal 纹理上限 16384（2026-12-17 调研） | 1:1 转到 sRGB 后 66.8 dB（**做色彩管理**）；1/16 是 42.0 dB、1/32 是 37.4 dB；预过滤 mip |
| ⑤ 构建、增量编译与链接 | 853 个包；debug 冷编译约 17 分钟；**改一行的 debug 增量 6 到 10 分钟**；`target` 5.0 GB；debug 二进制 135 MiB；release 没编完 | 119 个包；release 冷编译 7 分 43 秒；增量 1 分 40 秒到 4 分 34 秒；`target` 830 MB；二进制 46 MiB |
| ⑥ 常用控件 | 齐全；ColorPicker 自带 alpha | 核心控件齐；ColorPicker 的 alpha 要自己叠一条 |
| ⑦ 原生文件对话框、拖放、窗口装饰 | 代码路径通；测试平台里可替换对话框结果、可合成拖放事件；真实窗口待人工验证 | 代码路径通（T1b）；真实窗口四项待人工验证 |

两边都没量的：运行时的流畅度（帧时间、界面线程在后台满负荷时的响应延迟）。这一项留给 T9 的验收（`PLAN.md` §3.6）。gpui 在 Windows 与 Linux 上的无头渲染没有验证过（gpui-kit 的 `TESTING.md` 提到某个 0.3.x 的平台包没有 Windows 的无头渲染器，0.3.0 的情况未知）。

## 评审人的建议

按用户的口径，**建议 gpui 加 gpui-kit**。排在最前的两条它明显占优：有一个在三平台上出货多年的产品在用（①），中文走系统字体、请求 PingFang 能画（③）。它的短板主要是开发侧的：构建重、增量慢（⑤），元素树要自己挂标记才有 bounds（②）。这些有对策：GUI 的 crate 放在独立的 workspace 里，`target` 放到内置盘（T1b 时就记过这一条，现在探针的 `target` 在外置盘上，链接慢有一部分来自这里）；GUI 保持得很薄，重活都在 `yiyin-core`；多数迭代用 `cargo check` 与核心的测试，链接只在要看画面时做。release 的真实数字等机器空闲时补量，再定具体的开发循环。

rune 赢在构建轻（⑤）、元素树开箱即用（②）、做色彩管理（④）。如果选它，要接受两件用户看得见的事：macOS 上中文界面用的不是系统字体（Hiragino Sans GB 而不是 PingFang），以及它只有两个月大。

色彩管理那一条（④）不管选谁都要带到 T9：核心交给界面的是 sRGB 的图，真实窗口里要在广色域的屏上确认颜色对。

## 带进后面的事

1. GUI 选型等用户定。定了之后 T9 的任务书按这次的实测写：无头验证用 `HeadlessAppContext` 出 PNG、`VisualTestContext` 加 `debug_selector` 取 bounds、拖放与对话框走测试平台的注入；真实窗口要验的五项是窗口拖动最小化关闭、输入法候选框、Finder 拖入、原生多选面板、广色域屏上的颜色。
2. gpui 的 release 构建（冷编译、改一行的增量、二进制体积）由评审人在机器空闲时补量，预计一小时上下；不阻塞后面的任务。
3. `review-t1c.sh` 这次修了两处：变量名后面紧跟全角括号（`$f（`，之前的教训在别的脚本上修过，这份漏了），以及放行 `probes/rune-probe/scripts/compare_tree.py`。教训：新写的核对脚本要让它成功与失败两条分支都跑到，上次空跑时证据文件还不存在，只跑到了失败分支。
4. 识图链路这次的情况：GLM-Image-MCP 经 hub 调用两次都是 30 秒超时，pi 直读可用但一张要五六分钟。中途有一次是我把文件名记错（拷过去的还叫 `default.png`），两个工具报的「找不到」是对的，不算它们的问题。
5. 评审没有改任何探针源码。两处探针的小毛病（标题的「阴音」、tooltip 盖住按钮）留给后续的 omp 任务。
