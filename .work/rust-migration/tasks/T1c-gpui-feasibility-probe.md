# T1c — gpui 可行性探针，以及两个框架的同屏对比

## 背景

yiyin 的 Rust 版 GUI 原定用 `anomalyco/rune`，T1b 探针（`probes/rune-probe/`，rev `ef68f8bd65015466e4592123b2da3eae6c025ef7`）已把它必须打通的能力跑了一遍。之后 GUI 选型被重开：gpui 已经从 Zed 拆成独立的库并有无头渲染。本任务做两件事：把 T1b 那份能力清单（M1 到 M10）在 gpui 上原样跑一遍拿到可比的实测；再加一屏「对比屏」，让两个框架把同一屏内容各渲染一遍，供评审人比较图片缩小后的清晰度与中文用的字体。本任务是探针，不是产品代码。

gpui 侧固定版本（评审人 2026-12-17 核实）：crates.io 的 `gpui 0.3.0` 与 `gpui_platform 0.3.0`（2026-12-09，Apache-2.0）；组件库用 `longbridge/gpui-kit` 的 `1.0.0`（2026-12-14），它的缺省引擎锁的就是 `gpui = "=0.3.0"`。**不要启用 `gpui-fast`**（它自述是实验性的可选引擎）。gpui 现在的仓库是 `zed-industries/gpui`，Zed 仓库里的 `crates/gpui` 已经不存在，网上的旧资料会过时：API 一律以 0.3.0 的源码为准（拉下来之后在 cargo 的 registry 源码目录里，`CARGO_HOME` 是 `/Volumes/UNITEK/.cargo`；也可以用 `cargo metadata` 查到路径）。文档站 gpui.rs、gpui-kit.com 与源码有出入时，以源码为准，并把出入记进报告。

## 目标

1. 在 `probes/gpui-probe/` 建一个**独立**的 Cargo 包（不加入仓库根的 workspace），用上面固定的版本依赖 gpui 与 gpui-kit，实现「必须打通的能力」清单与对比屏，用 gpui 自带的无头方式产出快照与元素树作为证据。
2. 在 T1b 的 `probes/rune-probe/` 里**只加对比屏**（rev 不变），出同样的证据。

## 硬约束

1. 新文件只放在 `probes/gpui-probe/` 与 `probes/rune-probe/` 下（源码、`Cargo.toml`、`Cargo.lock`、`out/`、报告）。rune 侧只加对比屏相关的源码与输出，不改已有 M1 到 M10 的行为。不动 `crates/`、根 `Cargo.toml`、`electron/`、`web/`、`scripts/`、`package.json`、`.gitignore`、`static/`。
2. 仓库根是一个 Cargo workspace（`members = ["crates/*"]`）。探针包在它下面但不是成员，Cargo 解析时会往上找到根 workspace 并报错。解决办法：在 `probes/gpui-probe/Cargo.toml` 里写一个空的 `[workspace]` 表，让它自成 workspace 根。确认办法：在探针目录里跑 `cargo metadata --no-deps --format-version 1`，输出里的 `workspace_root` 必须是 `probes/gpui-probe` 自己；根 workspace 的 `Cargo.lock` 不因此变化。
3. rune 侧沿用 T1b 的 rev `ef68f8bd…`、同一个 git URL，不改依赖，所以 `probes/rune-probe/Cargo.toml` 与 `Cargo.lock` 一个字节都不许变。对比屏的源码放新文件（`src/bin/` 下的新文件会被 cargo 自动当成第二个可执行目标，包的依赖直接可用；放新模块也行）。已有文件尽量不动；确实要动（比如把共用的辅助函数抽出来）时，只许是不改变 M1 到 M10 行为的改动，并在报告里逐个写出改了哪个文件、为什么。T1b 留下的证据文件（`probes/rune-probe/out/` 下已有的）不许覆盖或删除。只读的源码副本在 `probes/.rune-src/`（T1b 留下的；不在就按 T1b 任务书第 4 条的办法重新取，只取要读的目录）。
4. 每个包的入口写 `#![forbid(unsafe_code)]`。
5. 从 GitHub 或 crates.io 拉取依赖失败时，按本机约定开代理（`px --up`），任务结束前 `px --stop`；只停你自己开的。拉取成功就不要动代理。
6. 不要执行任何 git 提交或推送。
7. 整个任务过程**不要打开可见窗口**。所有证据都来自无头方式；真人才能操作的项目列为「待人工验证」并写出步骤。
8. 本机内存 16 GB、交换区常满：同一时间只跑一个 `cargo` 构建。gpui 的冷编译会比 rune 长（依赖多），耐心等，不要重复启动。本次派遣的时限是 240 分钟，冷编译要二三十分钟属于预期。工作约定里那六项工程门槛（nextest、doctest、clippy、fmt、deny、machete）针对的是仓库根的 workspace，**本任务不在根 workspace 里跑任何 cargo 命令**（那是与本任务无关的全量构建，白占时间和内存）；探针包里只要求 `cargo build` 成功，编译警告在报告里列出。cargo 命令都在两个探针目录里发。
9. 对比屏用的图片素材在 `.work/rust-migration/runs/t1c-prep/assets/`（只读，不拷进 `probes/`）：`sonoma-6016.png`（6016×6016，细节丰富）、`native-240x160.png`（它正中的 240×160 裁切）、`preview-3576.png`（3576×3576，带印框与文字的合成结果）。运行时用 `--assets <目录>` 传入这个目录。

## 必须打通的能力

与 T1b 同一份清单、同一条判据。右列是评审人记下的 gpui 侧线索，**名字以 0.3.0 与 gpui-kit 1.0.0 的源码为准**，不对就在报告里更正。

| 编号 | 能力 | 要求 | gpui 侧线索 |
|---|---|---|---|
| M1 | 构建 | `cargo build --release` 成功；另出一个 debug 构建（元素的 bounds 只在 debug 构建里记录） | — |
| M2 | 无头快照 | 出 PNG 快照、出元素树 JSON、执行输入脚本（提交 ASCII 与中文、点击） | `test-support` 特性下 `HeadlessAppContext::with_platform(text_system, assets, \|\| gpui_platform::current_headless_renderer())`，配合 `Window::render_to_image()`（返回 BGRA；macOS 上走 Metal，不需要可见窗口）。普通的 `#[gpui::test]` 测试平台**不配渲染器**，不显式注入拿不到像素。元素树用 `debug_a11y_tree_json()`（有 role、label、value，没有 bounds），bounds 另走 `debug_selector` 加 `debug_bounds`。输入用 `VisualTestContext` 的 `simulate_click`、`simulate_keystrokes`、`simulate_input`、`simulate_mouse_*` |
| M3 | 窗口 | 900×730、无系统装饰、自绘标题栏含拖拽区、`-` 最小化与 `x` 关闭两个按钮，分别绑定最小化与退出 | `WindowOptions` 的 `titlebar: None`；拖拽 `start_window_move`；`minimize_window`、`remove_window` |
| M4 | 中文界面 | 标题栏与正文显示中文文案，默认主题下不得出现方块或缺字 | 另记下默认字体画中文时实际落到哪一族（对比屏第 1 行） |
| M5 | 自定义字体 | 运行时按文件路径加载 `web/assets/font/春风楷.ttf`，用它渲染一行中英混排，例如 `ILCE-7M4 f/1.8 ISO100 春风楷` | `add_fonts` 传入字体字节；`Font.family` 是 `SharedString`，运行时的字体名可以直接用 |
| M6 | 文本输入 | 一个单行输入框。输入脚本能提交 ASCII 与中文并把值写进元素树 | gpui-kit 的输入组件，或自绘 |
| M7 | 拖拽文件 | 接收从文件管理器拖入的文件，列出路径 | `on_drop` 与 `ExternalPaths` |
| M8 | 文件对话框 | 调用原生打开文件对话框（可多选），把结果显示出来 | `prompt_for_paths`（选项里 `files: true`、`multiple: true`） |
| M9 | ColorPicker | 窗口里放 gpui-kit 的 `ColorPicker`（带 alpha），元素树能读出当前颜色（含 alpha） | — |
| M10 | 常用控件 | 各放一个 `Slider`、`Switch`、`Select`、`Dialog`、`Popover`、`Tooltip`、`Accordion`，快照里可见 | 名字以 gpui-kit 1.0.0 为准 |

M7、M8 需要真人操作才能完整验证。要求是：代码实现到位；查清 gpui 的无头方式能不能注入（拖放事件能不能由 `VisualTestContext` 合成、文件对话框的结果能不能在测试平台上替换），能就用并写进证据；不能就列为「待人工验证」，并写出一步一步的人工验证步骤。输入法候选框同理（官方文档写明输入模拟「不走原生输入」），列为待人工验证。

## 对比屏

两个框架按下面同一份规格各渲染一遍。规格里的坐标都是缩放因子 1 下的像素，原点在左上角。

- 画布 900×730，背景白色（`#ffffff`）。顶部 40 像素是标题栏：左边文字「壹印」，右边两个按钮「-」与「x」（间距与位置自定，但要在元素树里能找到）。
- 图片与文字的字体行：

| 位置与尺寸 | 内容 |
|---|---|
| (24, 64)，376×376 | `sonoma-6016.png` 缩到十六分之一 |
| (24, 456)，188×188 | 同一张缩到三十二分之一（文件队列缩略图的大小） |
| (232, 456)，240×160 | `native-240x160.png` 原尺寸 |
| (424, 64)，357×357 | `preview-3576.png` 缩到约十分之一 |
| x = 500，y = 440 起每 26 像素一行，共 6 行 | 字体行，见下表 |

| 行 | 字体族 | 字号 | 文本 |
|---|---|---|---|
| 1 | 不指定（框架的默认字体） | 16 | `中文界面 默认 Aa 123` |
| 2 | `PingFang SC` | 16 | `中文界面 PingFang SC 冬天的雪` |
| 3 | `春风楷`（文件 `web/assets/font/春风楷.ttf`） | 16 | `中文界面 春风楷 ILCE-7M4 f/1.8 ISO100` |
| 4 | `FrederickatheGreat`（文件 `web/assets/font/FrederickatheGreat.ttf`） | 16 | `ILCE-7M4 f/1.8 ISO100 1/125` |
| 5 | `Menlo` | 16 | `Menlo 0123456789 f/1.8` |
| 6 | 不指定（框架的默认字体） | 28 | `壹印 印框 冬天的雪` |

- 控件行在 y = 640 到 710：滑块（x 24 到 200，范围 0 到 100，值 40）、开关（x 240，开）、下拉（x 320，显示 `JPEG`）、输入框（x 400 到 600，占位文字 `ISO 100`）、按钮（x 640，文字 `导出`）。用各框架组件库里现成的控件，布局尺寸对不上时取最接近的，并在元素树里给出真实 bounds。
- 某一族字体框架用不了（例如 rune 在 macOS 上画不了 PingFang，见它的 `crates/rune-text/src/fonts/system_fonts/chinese.rs` 注释）时照样渲染这一行，并在报告里写明实际落到了哪一族。
- **缩放用框架的缺省方式**，不给过滤参数。如果框架提供缩放质量选项，再用它认为「最高质量」的设置多出一张，文件名带 `-hq`，报告里写明用的什么选项。
- 文字的抗锯齿与定位按框架缺省；报告里记下有没有 LCD 亚像素抗锯齿。
- 输出（两个探针各自的 `out/` 下）：`compare-1x.png`、`compare-2x.png`（缩放因子 2）、`compare-hq-1x.png`（有高质量选项时）、`compare-tree.json`（每个区域的 bounds、文字内容、实际用的字体族）。框架的缩放因子不能设成 2 时写明。
- rune 在该 rev 的 `Family::Named` 只收 `&'static str`：对比屏的字体名是固定的一组，`Box::leak` 成 `&'static str` 即可。图片用 `El::pixels(&Pixels)`，PNG 解码用它自带的。

## 验收清单

评审人将逐项核对：

1. `probes/gpui-probe/Cargo.lock` 里 gpui、`gpui_platform`、gpui-kit 的版本正是上面固定的几个，来源写清楚；探针目录下 `cargo metadata --no-deps` 的 `workspace_root` 是探针自己；根 workspace 的 `Cargo.lock` 没有变化；`probes/rune-probe/Cargo.lock` 里 rune 家族的 rev 仍是 `ef68f8bd…`。
2. gpui 的 `cargo build --release` 与 debug 构建都成功。报告里有：冷编译耗时、改一行后的增量编译耗时、`target` 目录体积、依赖 crate 总数（`cargo metadata` 统计）、可执行文件体积。T1b 的同口径数字在 `.work/rust-migration/tasks/T1b/omp-report.md` 的性能一节（rune：依赖 118 个、`target` 830 MB、二进制约 48.5 MB、冷编译约 7 分 43 秒、增量 1 分 40 秒到 4 分 34 秒），报告里把 gpui 的数字与它并排列出。
3. `probes/gpui-probe/out/` 下有：默认主题与深色主题各一张 PNG 快照、元素树 JSON、输入脚本执行后的元素树 JSON。评审人会打开 PNG 目检中文与自定义字体的渲染。
4. 元素树 JSON 里能找到：标题栏按钮、输入框的值、ColorPicker 的颜色（含 alpha）。
5. M1 到 M10 每项在报告里有明确结论：通过 / 待人工验证 / 失败，并附证据位置。
6. 对比屏：两个探针的 `out/` 里 `compare-*.png` 与 `compare-tree.json` 齐全；元素树里各区域的 bounds 与规格相差不超过 1 像素。
7. 报告里有 gpui 在无头模式下「进程启动到第一张图」的耗时，以及第一次渲染含中文的界面时有没有多秒的停顿。背景：macOS 上每个进程第一次按名字建 PingFang 字体要等 2 到 4 秒（系统按需激活字体），要看 gpui 的文字系统会不会撞上、启动时怎么表现。
8. `git status --short` 中只有 `probes/` 下的新增或改动属于本任务。

## 实施报告

`probes/gpui-probe/REPORT.md`，与 `.work/rust-migration/tasks/T1c/omp-report.md` 内容相同，用中文。**实现一完成就先写完报告**，然后才跑测量，把数字补进去。内容包含：

- 固定版本的依赖写法与需要的系统前置条件。
- 每项能力的实现方式与对应 API（函数、类型名照抄源码）。
- 踩到的坑：文档与源码不一致之处、编译警告、链接问题、平台差异。
- 性能数据（第 2、7 条要的各项），与 T1b 的 rune 数字并排。
- 两个框架无头能力的逐项对比：快照、元素树（带不带 bounds）、输入脚本、拖放与对话框能否脚本化、缩放因子 2 能不能出图。
- 待人工验证项的操作步骤。
- 你对用 gpui 做 yiyin 正式 GUI 的判断：最大的三个风险。
