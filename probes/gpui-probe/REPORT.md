# T1c gpui 可行性探针与对比屏 — 实施报告

## 1. 概览

本任务在 `probes/gpui-probe/` 建了一个独立 Cargo 包（不加入仓库根 workspace），固定使用 `gpui 0.3.0`、`gpui_platform 0.3.0` 与 `gpui-kit 1.0.0`，实现并把 T1b 的 M1–M10 能力清单在 gpui 上跑了一遍；同时新增一屏 900×730 的「对比屏」，让 gpui 与 rune 按同一份坐标与字体规格各渲染一次。rune 侧只在 `probes/rune-probe/src/bin/compare.rs` 新增对比屏可执行目标，未改动 `probes/rune-probe/Cargo.toml`、`Cargo.lock`、已有 M1–M10 源码和已有 `out/` 证据。

全程没有执行 git 提交、推送、改写历史或切换分支；没有打开可见窗口；所有截图与元素树来自无头入口。唯一范围偏差：调试 gpui 冷编译时有一条后台命令漏写了 `cd probes/gpui-probe`，在仓库根目录跑了一次增量 `cargo build`（只编译了既有的 `yiyin-cli`，1 分 24 秒），没有修改根 workspace 任何文件或 `Cargo.lock`；之后所有 cargo 命令都在探针目录内执行。

## 2. 固定版本依赖与系统前置条件

### 2.1 gpui 侧

`probes/gpui-probe/Cargo.toml`：

- `[package] name = "gpui-probe"`、`version = "0.1.0"`、`edition = "2024"`、`publish = false`；带一个空 `[workspace]` 表，使探针自成 workspace 根。
- 依赖：
  - `gpui = { version = "=0.3.0", features = ["test-support"] }`
  - `gpui_platform = { version = "=0.3.0", features = ["test-support"] }`
  - `gpui-kit = { version = "=1.0.0", features = ["test-support"] }`
  - `image = { version = "0.25", default-features = false, features = ["png"] }`（与 gpui 的传递依赖同版本，用于素材 PNG 解码与快照编码）
  - `serde_json = "1"`
- 未启用 `gpui-fast`。`gpui-kit 1.0.0` 默认特性为 `gpui-pre`、`component`、`assets`、`x11`、`web-threads`，不含 `gpui-fast`。`Cargo.lock` 中因 `gpui-kit` 的可选依赖解析出现一条 `gpui-fast 0.1.23` 条目，但未启用也未编译：debug 构建日志中 `gpui-fast` 命中 0 次，`target/debug/build` 下没有 `gpui-fast` 构建目录。
- `Cargo.lock` 关键条目：`gpui 0.3.0`、`gpui_platform 0.3.0`、`gpui-kit 1.0.0`，`source` 均为 `registry+https://github.com/rust-lang/crates.io-index`。
- `cargo metadata --no-deps --format-version 1` 的 `workspace_root` 为 `/Volumes/UNITEK/Documents/Development/yiyin/probes/gpui-probe`；根 workspace 的 `Cargo.lock` 修改时间仍是 2026-12-17 13:42、大小 27734 字节，未被改动。
- 系统前置：macOS arm64 27.3（26C5035r）、Rust/Cargo 1.100.1；gpui 无头渲染走 Metal（`gpui_platform::current_headless_renderer()` 返回 `gpui_platform_macos::metal_renderer::MetalHeadlessRenderer`），文字度量走 CoreText（`gpui_platform_apple::AppleTextSystem`）。

### 2.2 rune 侧

- `probes/rune-probe/Cargo.toml` 与 `Cargo.lock` 一字节未改：`Cargo.lock` 中 `anomalyco/rune` 的 27 处 rev 均为 `ef68f8bd65015466e4592123b2da3eae6c025ef7`；两个文件的 SHA-256 构建前后相同。
- 新增 `probes/rune-probe/src/bin/compare.rs`（入口含 `#![forbid(unsafe_code)]`），Cargo 自动生成第二个可执行目标 `compare`；已有 `src/main.rs`、`src/titlebar.rs`、`src/ui.rs` 未改，T1b 的 `out/default.png` 等既有证据时间戳保持 2026-12-16 21:35 未被覆盖。
- 对比屏运行时同样用 `--assets <目录>` 传入素材目录；rune 的 CLI 把未知参数收进 `extra_args`，`State::default()` 直接读 `std::env::args()` 解析该参数。

## 3. 模块清单与实现位置（gpui 探针）

| 文件 | 行数 | 作用 |
|---|---:|---|
| `src/main.rs` | 61 | 入口，`#![forbid(unsafe_code)]`，解析 `--mode probe/compare/real-window`、`--assets`、`--out` |
| `src/fonts.rs` | 96 | 运行时从文件加载 `春风楷.ttf` 与 `FrederickatheGreat.ttf`，`TextSystem::add_fonts`，用 `TextSystem::all_font_names()` 确认实际族名 |
| `src/images.rs` | 55 | 用 `image` crate 解码三张 PNG，交换红蓝通道成 BGRA 后包装为 `gpui::RenderImage` |
| `src/probe_view.rs` | 476 | M3–M10 的主界面与状态：标题栏、输入框、ColorPicker、Slider、Switch、Select、Accordion、拖放区、文件对话框按钮、Popover、Tooltip、Dialog 触发器 |
| `src/compare_view.rs` | 361 | 对比屏画面：900×730 白色画布、标题栏、四张图、六行字体、五个控件 |
| `src/harness.rs` | 571 | 无头运行器：`HeadlessAppContext` 出 PNG，`TestAppContext`/`VisualTestContext` 出元素树与输入脚本，生成 `compare-tree.json`；另有真实窗口入口 `run_real_probe` |

所有公共模块/类型/函数都带中文 rustdoc；生产代码没有 `.unwrap()` / `.expect()`；单文件均低于 600 行硬上限（`harness.rs` 571 行、`probe_view.rs` 476 行超过 400 行目标，作为探针保留在一个文件内，已在报告说明）。

## 4. M1–M10 结论

| 编号 | 能力 | 结论 | 实现与证据 |
|---|---|---|---|
| M1 | 构建 | debug 通过；release 未完成（会话时限内仍在编译 `gpui v0.3.0`，如实记为未通过/未验证） | `Cargo.toml`；debug 构建 `target/debug/gpui-probe` 成功且 0 警告；`cargo build --release` 多轮尝试均被 600–1800 秒工具超时或会话时限打断，未产出 `target/release/gpui-probe`（详见 §5） |
| M2 | 无头快照 / 元素树 / 输入脚本 | 通过 | `src/harness.rs`：`HeadlessAppContext::with_platform(text_system, Arc::new(gpui_kit::assets::Assets), gpui_kit::platform::current_headless_renderer)` + `HeadlessAppContext::capture_screenshot`（内部 `Window::render_to_image()`）；`Record`/元素树用 `TestAppContext::single()` + `VisualTestContext`，`Window::debug_a11y_tree_json()`，`VisualTestContext::debug_bounds`；证据 `out/default.png`、`out/dark.png`、`out/overlays.png`（均 900×730）、`out/tree.json`、`out/tree-dark.json`、`out/overlays-tree.json`、`out/tree-after-input.json`、`out/tree-after-script.json` |
| M3 | 窗口与自绘标题栏 | 代码完成；无头树通过；真实窗口待人工验证 | `src/probe_view.rs::titlebar` 自绘 44px 标题栏（`titlebar`/`titlebar-title`/`titlebar-minimize`/`titlebar-close`），拖拽区 `.on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())`，最小化 `window.minimize_window()`，关闭 `window.remove_window()`；`src/harness.rs::run_real_probe` 使用 `WindowOptions { window_bounds: 900×730, titlebar: None, app_owns_titlebar_drag: true }` 与 `gpui_kit::open_window`；真实拖窗、最小化、关闭见 §9 待人工验证 |
| M4 | 中文界面 | 通过 | `out/default.png`、`out/dark.png` 目检无方块/缺字；`out/tree.json` 中标题栏与状态文案为中文；默认字体为 gpui-kit `Theme.font_family = ".SystemUIFont"`，macOS 平台经 `font_name_with_fallbacks` 映射到 `.AppleSystemUIFont`（SF Pro）；用 CoreText 实测 `.AppleSystemUIFont` 对中文的自动回退族为 `.PingFang UI SC`（见 §7） |
| M5 | 自定义字体 | 通过 | `src/fonts.rs::load_fonts` 从运行时路径读取 `web/assets/font/春风楷.ttf` 和 `FrederickatheGreat.ttf`，调用 `TextSystem::add_fonts(vec![Cow::Owned(bytes)])`；`all_font_names()` 找到实际族名 `Slidechunfeng` 与 `Fredericka the Great`；`out/tree.json` 的 `font-note` 与状态记录这两个族名；`out/default.png` 中 `ILCE-7M4 f/1.8 ISO100 春风楷` 以手写体混排渲染 |
| M6 | 文本输入 | 通过（真实 IME 待人工验证） | gpui-kit `Input`/`InputState`；`src/probe_view.rs::ProbeView::new` 用 `Context::subscribe_in` 订阅 `InputEvent::PressEnter`；脚本在 `out/tree-after-input.json` 中 `state.input_value = "Hello 123 中文输入"`、`state.submitted = "Hello 123 中文输入"`，a11y 树 `TextInput` 节点 `value=Hello 123 中文输入`、`probe-submitted` 节点 `已提交：Hello 123 中文输入` |
| M7 | 拖拽文件 | 脚本注入通过；真实文件管理器拖入待人工验证 | `src/probe_view.rs` 的 `drop-zone` `.on_drop(...)` 读取 `ExternalPaths::paths()`；`src/harness.rs::script_pass` 通过 `VisualTestContext::simulate_event(FileDropEvent::Entered/Pending/Submit/Ended)` 注入合成拖放；`out/tree-after-script.json` 中 `state.dropped = ["/tmp/from-finder/photo-01.jpg", "/tmp/from-finder/notes.txt"]`，`probe-dropped-summary` 列出 2 个路径 |
| M8 | 文件对话框 | 测试平台替换通过；真实 NSOpenPanel 待人工验证 | `src/probe_view.rs::open_files` 调用 `cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some("选择多个文件".into()) })`，异步接收结果；`src/harness.rs` 点击 `probe-open-files` 后断言 `visual.did_prompt_for_paths()` 为真，再用 `TestAppContext::simulate_path_prompt_response` 返回 3 个路径；`out/tree-after-script.json` 中 `state.picked` 为 `/tmp/picked/a.raw`、`/tmp/picked/b.nef`、`/tmp/picked/说明.txt`，`probe-picked-summary` 列出 3 个路径 |
| M9 | ColorPicker | 通过 | `src/probe_view.rs` 放 gpui-kit `ColorPicker` + `ColorPickerState::default_value(hsla(0.58, 0.72, 0.55, 0.75))`；状态节点 `probe-color-value` 为 `ColorPicker 当前颜色：#3a90dfbf（alpha=0.75）`，`tree.json` 的 a11y 节点与 `state` 中都可读出 8 位 RGBA 与 alpha；`overlays.png`/`overlays-tree.json` 打开选择器面板可见色板与 `#3A90DFBF` 输入框 |
| M10 | 常用控件 | 通过 | gpui-kit `Slider`（`SliderState` 0..100、值 40）、`Switch`（默认开，脚本点击后 `state.switch_on=false`）、`Select`（选项「标准/人像/风光」，默认「标准」）、`Dialog`（`WindowExt::open_dialog` + `DialogEntrance::None`，在 `out/overlays.png` 中可见「对话框 Dialog」与「对话框正文：中文 + ASCII 123」）、`Popover`（`Popover::new` + `default_open`/`on_open_change`，`out/overlays.png` 与 `tree-after-script.json` 可见「Popover 内容：中文文案」）、`Tooltip`（`Tooltip::new("提示 Tooltip：中文说明").build(window, cx)`，`out/overlays.png` 可见提示条，a11y 有 `Tooltip` 角色节点）、`Accordion`（展开「基础设置 Accordion」，显示「手风琴展开的内容：中文与 ASCII 混排 test 123」） |

**M2 输入脚本细节**：`VisualTestContext::simulate_click` 点击输入框中心、点击开关中心；`gpui_kit::test::TestWindowExt::input("Hello 123 中文输入", cx)` 逐字符发送按键事件（带 `key_char`，能输入 Unicode 字符）、`press("enter")` 提交；`VisualTestContext::simulate_event` 注入文件拖放；`TestAppContext::simulate_path_prompt_response` 替换文件对话框结果；`TestWindowExt::click("probe-popover-trigger")` 点击 Popover 触发器。图形界面模式下没有原生 IME 候选窗参与，官方文档说明模拟输入不走原生输入。

**M3 真实窗口**：`src/harness.rs::run_real_probe`（`--mode real-window`）是给人工验证用的真实窗口入口，编译通过但自动化过程没有运行它（不打开可见窗口）。其 `WindowOptions` 明确设置 `titlebar: None` 与 `app_owns_titlebar_drag: true`，标题栏按钮分别在视图层绑定到 `Window::minimize_window` 与 `Window::remove_window`。无头入口 `HeadlessAppContext::open_window` 自己固定使用 `WindowOptions { focus: false, show: false, ..Default::default() }`，因此无头快照里的 `WindowOptions.titlebar` 不是由测试传进去的；这一点在报告里如实说明。

## 5. 性能数据与构建（同一口径与 T1b rune 并排）

| 指标 | gpui probe（本次实测） | rune probe（T1b 报告同口径） |
|---|---|---|
| 冷编译耗时 | **release 未完成**：`target/release` 首轮 30 分钟超时，已编译 421 个依赖 crate；第二轮 15 分钟超时，正在编译 `gpui v0.3.0`；第三轮在报告定稿时仍在继续（未产出 release 可执行文件）。**debug**：首次依赖编译 11 分 07 秒（到 `gpui-probe` 报 3 个编译错误）＋修错后 5 分 55 秒（含链接 141 MB debug 可执行文件），合计约 17 分 02 秒到首个成功 debug 二进制；后续单文件修改的 debug 增量重编译/链接实测 9 分 52 秒和 10 分 06 秒 | 约 7 分 43 秒（依赖阶段 319.84 秒 + 探针编译链接 143.23 秒） |
| 改一行后的增量编译耗时 | release 未测（release 冷编译未完成）；debug 增量实测（单文件改动）5 分 55 秒、9 分 52 秒、10 分 06 秒（链接占大头） | 观测 103.69s、104.41s、143.23s、180.20s，最差 277.72s（release 链接占大头） |
| `target` 目录体积 | debug 3.7 GB；release 部分构建正在追加（报告定稿时 `du` 因大量小文件与并发编译未完成精确统计） | 830 MB |
| 依赖 crate 总数 | `Cargo.lock` 有 853 个 `[[package]]` 条目（含可选依赖，如未启用的 `gpui-fast`）；`cargo metadata` 完整依赖计数在会话时限内未跑（`cargo metadata --no-deps` 已确认 workspace_root 为探针目录） | 118 个依赖（119 个包 = 1 本地 + 27 rune family + 91 crates.io） |
| 可执行文件体积 | debug：141,775,224 字节（约 135.2 MiB）；release：未产出（release 构建未完成） | 48,505,968 字节（约 46.26 MiB） |
| 编译警告 | debug 最终构建 0 警告；release：未完成构建，已编译依赖段无错误输出 | 最终构建无警告 |
| rune 对比屏可执行文件 | — | `target/release/compare` 48,028,032 字节（约 45.80 MiB） |

**无头首图与中文字体激活（验收第 7 条）**：debug 二进制在无其它构建并发时，`out/timing.json` 记录进程启动到第一张 PNG（`process_start_to_first_png_ms`）为 **3608 ms**，其中 `headless_init_ms` 3050 ms、`open_window_ms` 3323 ms、包含中文的第一帧 `first_render_including_chinese_ms` 仅 3 ms、`capture_screenshot_ms` 282 ms。第一次渲染含中文界面**没有**出现多秒停顿：中文字形在首帧内 3 ms 完成，没有撞上 macOS 按需激活 PingFang 的 2–4 秒等待（本机 PingFang 已可用/相关回退族已解析；冷启动大头是 Metal 无头渲染器与窗口初始化）。多次运行的计时见 `out/timing.json`（只有一次正式记录；并发编译时的另两次观察到 18000+ ms，属于内存/磁盘压力，不作为正式数字）。

## 6. 踩到的坑（文档与源码出入、平台差异、链接问题）

1. **gpui 普通 `#[gpui::test]` 测试平台没有渲染器**：`TestAppContext::single()` 的测试窗口默认 `renderer: None`，调用 `Window::render_to_image()` 会返回 `render_to_image not available: no HeadlessRenderer configured`；必须用 `HeadlessAppContext::with_platform(text_system, assets, || gpui_platform::current_headless_renderer())` 才能拿到像素。普通 `VisualTestContext` 只用于元素树、`debug_bounds` 与输入脚本，不用于 PNG。
2. **测试窗口默认缩放因子是 2.0**：`TestWindow::new` 里注释 “Preserve the test platform's historical 2x default”。不显式调用 `simulate_window_scale_factor_change(1.0)` 时，`capture_screenshot` 出来是 1800×1460 而不是 900×730；本探针对 `default/dark/overlays/compare-1x` 显式设 1.0，对 `compare-2x` 设 2.0。
3. **`debug_selector` 只在 debug 构建且启用 `test-support` 时记录**：gpui 源码 `InteractiveElement::debug_selector` 的 `#[cfg(any(test, all(debug_assertions, feature = "test-support")))]` 分支才写 `interactivity().debug_selector`，release 构建里是 no-op；因此元素的真实 bounds 必须由 debug 二进制采集。`debug_a11y_tree_json()` 返回的 JSON 有 `role`/`label`/`value`/`element_id`/`view`/`source_location`，**没有 bounds**，bounds 要另用 `VisualTestContext::debug_bounds(&'static str)`（静态字符串参数）逐个查。
4. **gpui a11y 树对普通文本与部分控件的行为**：普通 `div().child("中文")` 的文本节点在本版本 0.3.0 的 a11y JSON 中没有作为独立 `Label` 暴露（树里能见到的是有 `role`/`aria_label` 的节点、TextInput、Button、Slider、Switch、ComboBox、Dialog、Tooltip 等）。本探针把需要机器读取的状态（提交文本、颜色 RGBA、滑块值、下拉值、拖入/对话框路径、字体族）都显式挂到 `role(Role::Label)` + `aria_label` + `aria_value` 的节点上，避免依赖不可见的静态文字。
5. **`debug_selector` 的闭包签名**：它接收 `FnOnce() -> String`，不是直接 `&str`；对于静态键写成 `.debug_selector(|| "key".to_string())`。`VisualTestContext::debug_bounds` 也只接受 `&'static str`，所以各选择器是编译期固定字符串列表。
6. **gpui `RenderImage` 的字节序**：`RenderImage` 文档写明内部是 **BGRA**；gpui 自己的 `decode_static_image_from_decoder` 解码后会 `pixel.swap(0, 2)`。直接用 `image` crate 解码成 RGBA 后塞进 `RenderImage` 会出现红蓝互换（初版 `compare-1x.png` 颜色明显偏灰紫）；`src/images.rs` 增加 `pixel.swap(0, 2)` 后颜色与 rune 侧一致。
7. **Dialog 入场动画导致首帧不可见**：gpui-component 的 `Dialog` 默认 `DialogEntrance::SlideDown`，测试/无头连续两次立即渲染时动画处于起始帧（透明度/位移未落定），a11y 树已有 `dialog-0` 节点但 PNG 中看不到对话框；改为 `.entrance(DialogEntrance::None)` 后 `out/overlays.png` 里正常显示「对话框 Dialog」。gpui-kit 的 `TESTING.md` 也提示旧动画使用 wall time、测试时钟不推进动画。
8. **`gpui-kit` 文档与固定版本出入**：`TESTING.md` 提到 “the pinned GPUI 0.3.8 platform crate has no Windows headless renderer”，而本任务固定的是 `gpui/gpui_platform 0.3.0`；该文档只能作为行为参考，API 全部以 `gpui-0.3.0`、`gpui-base-1.0.0`、`gpui-component-1.0.0` 源码为准。
9. **`gpui-kit` 的 `test-support` 特性需要显式开启**：`gpui-kit` 自身 `features = {}`，`test-support` 与 `gpui-pre`、`component`、`assets` 等都在 `features2`；不加 `features = ["test-support"]` 时 `gpui_kit::test::{TestWindowExt, ...}` 模块不会存在。`gpui`/`gpui_platform` 的 `test-support` 同样需要显式打开（`gpui` 的 `test-support` 还会拉上 `wayland`/`x11`/`proptest` 等）。
10. **`TestAppContext::open_window` 与 `HeadlessAppContext::open_window` 的签名差异**：前者闭包返回 `V: Render`（本探针返回 `Root::new(...)` 值），后者闭包返回 `Entity<V>`（需要 `cx.new(|cx| Root::new(...))`）；一开始按同一写法写会让 `Entity<Root>` 不满足 `Render` trait 报 E0277。`gpui-kit` 自带 `gpui_kit::open_window` 会在内部包 `Root` 并异步返回 `Task<Result<(AnyWindowHandle, Entity<V>)>>`，真实窗口入口用这个 API 并在 `App::run` 里 `.detach()`。
11. **`OpenWindow` 的真实窗口选项与无头选项不共用**：`HeadlessAppContext::open_window` 内部固定 `WindowOptions { focus: false, show: false, ..Default::default() }`，无法传 `titlebar: None`；所以 M3 的真实窗口选项拆到 `run_real_probe`（人工验证入口），无头验证只覆盖标题栏渲染与按钮点击绑定。
12. **gpui `Popup`/`Popover` 点击与 `default_open`**：`Popover::default_open(true)` 在 `overlays` 场景能显示内容；如果只写 `default_open(false)` 并在脚本里点击触发器，触发器的打开状态由 BasePopover 内部维护，需要通过 `.on_open_change` 才能同步回应用状态（否则应用 `state.popover_open` 仍是 `false`，但面板已经打开）。本探针补了 `on_open_change`，脚本后 `state.popover_open = true`，且树里能找到 `probe-popover-content` 的 bounds。
13. **gpui `Input` 的 a11y id**：`Input::new(&state).id("probe-input-field").accessibility_id("probe-input-field")` 后，a11y 树中该 `TextInput` 节点的 `element_id` 仍显示为 `Name("input-state")`（编辑器语义节点 id），但 `role`、`label`、`value` 都正确；验证输入框值应看 `value`，不要只按 `element_id` 搜。
14. **rune 的 `Family::Named` 只收 `&'static str`，且实际族名与文件名不同**：`春风楷.ttf` 的 name 表英文族名是 `Slidechunfeng`（中文名 `演示春风楷`），`FrederickatheGreat.ttf` 的英文族名是 `Fredericka the Great`（不是文件名 `FrederickatheGreat`）。对比屏在 `poll` 里 `tx.add_font(bytes)` 后取返回的实际族名并 `Box::leak` 成 `&'static str`，再传给 `Family::Named`；`compare-tree.json` 同时记录请求族名、树里 `textStyle.family` 与实际族名。
15. **rune 的 PNG 解码**：`crates/` 里没有单独公开的 PNG→`Pixels` 便捷函数；`rune-image` 公开了 `probe_raster`、`raster_rgba_contain`、`Pixels::from_rgba`，且 `rune` 根重导出这些类型/函数。对比屏用 `raster_rgba_contain(&bytes, w, h, ImageLimits::new())` 获得 RGBA8（不预缩放，6016×6016 输出 144.8 MB 在默认 256 MiB 上限内），再 `Pixels::from_rgba` 交给 `El::pixels(&pixels)` 按元素尺寸由 rune 默认缩放路径缩放。
16. **rune 的 PingFang SC 与默认 CJK 回退**：rune-text 源码 `system_fonts/chinese.rs` 与 `apple_names.rs::is_pingfang` 说明 macOS PingFang 字体轮廓在 `hvgl` 表、Rune 无读取器，扫描器会拒绝该面；`Family::Named("PingFang SC")` 的树记录仍显示请求名 `PingFang SC`，但实际中文落回系统 CJK 回退族（第 1/6 行与第 2 行目检都是无衬线中文，`Hiragino Sans GB`/`Inter` 回退链）。本机 `/System/Library/Fonts` 有 `Hiragino Sans GB.ttc`、`STHeiti`。
17. **字体抗锯齿**：gpui 在 macOS 的 `AppleTextSystem::text_rendering_mode` 返回 `TextRenderingMode::Grayscale`，rasterize glyph 用 `RasterizationOptions::GrayscaleAa`，**无 LCD 亚像素抗锯齿**；rune 的默认 `FontSmoothing` 在 macOS 是 `On`（`coretext_match.rs` 文档与 `Default` 实现：CoreGraphics 灰度抗锯齿 + font smoothing 轮廓膨胀），同样**不是 LCD 亚像素 RGB**。两个框架默认都不做 LCD 亚像素渲染。
18. **rune 与 gpui 在显微镜下的颜色差异**：修复 gpui `RenderImage` 的 BGRA 字节序后，两框架显示的素材颜色基本一致（初版错色来自红蓝通道互换；修复后两图主色均为蓝/橙/绿）。图像缩小时两个框架默认采样路径不同（rune 默认 `ImageFilter::Linear` 双线性+预过滤 mip；gpui 走 Metal 纹理采样，接口未暴露过滤选项）。
19. **构建 / 链接耗时与内存**：gpui 依赖图大（`Cargo.lock` 853 个包），本机 16 GB 内存下 debug 链接 141 MB 可执行文件耗时 10 分钟级；rune 侧因 `rune`/`rune-kit-core` 等大型 crate 在 `cargo build --release --bin compare` 时编译/链接也很重（首次 15 分钟被工具超时打断，续编后完成）。gpui 与 rune 的大二进制均带来明显磁盘/内存压力（`target/debug` 3.7 GB）；按任务约定同一时间只跑一个 cargo 构建。
20. **官方旧资料与源码差异**：`gpui::Font` 字段是 `family: SharedString`（与任务书线索一致），但 gpui-kit 组件样式入口常用 `Theme.font_family`（默认 `.SystemUIFont`）与 `Styled::font_family`；`TextStyle` 在 gpui 里是 `TextStyle` 结构但用于文本绘制的是 `Window::text_style()` / `Styled::text_size`；文档站 gpui.rs 的旧示例不能直接照抄，以 0.3.0 源码为准。另 `gpui-component` 的 `Dialog` 用 `Dialog::new(cx: &mut App)` / `window.open_dialog(cx, |dialog, _, _| ...)`，而 `WindowExt` 是 gpui-component 的 trait（`gpui_kit::component::WindowExt`），不是 gpui 自带方法。

## 7. 默认字体实际落到的族（M4 与对比屏第 1 行）

- gpui：默认 `Theme.font_family = ".SystemUIFont"`；Apple 平台 `gpui_platform_apple::text_system` 在 `load_family` 中调用 `gpui::font_name_with_fallbacks(name, ".AppleSystemUIFont")`，实际主族是系统 UI 字体（SF Pro）。CoreText 排版 `CTLine` 会自动做字形回退；用 CoreText 独立实测（`CTFontCreateWithName(".AppleSystemUIFont")` + `CTFontCreateForString` 对中文字符串）得到的回退族为 `.PingFang UI SC`。因此对比屏第 1 行实际中文落到 `.PingFang UI SC`、拉丁落到 `.AppleSystemUIFont`，没有缺字。
- rune：默认 sans 是内嵌 `Inter`（400/500/600 权重），CJK 回退由 `script_fonts`/`system_fonts` 提供；在 macOS 扫描到的中文回退族为 `Hiragino Sans GB`（`compare-tree.json` 第 1/6 行 `textStyle.family` 即 `Hiragino Sans GB`，拉丁为 `Inter`）。第 2 行请求 `PingFang SC` 时因 `hvgl` 轮廓不可读而回退，实际显示与第 1 行相同的中文回退（`Inter` + `Hiragino Sans GB`）。

## 8. 对比屏实现与验证

### 8.1 gpui 侧（`src/compare_view.rs` + `src/harness.rs::run_compare`）

- 画布 900×730、背景 `white()`（`#ffffff`）、黑色文字；所有区域用 `.absolute().left(px(..)).top(px(..))` 定位。
- 标题栏 `titlebar` [0,0,900,40]、`titlebar-title`（文本「壹印」）、`titlebar-minimize`（「-」）、`titlebar-close`（「x」）。
- 四张图片区域：`img-sonoma-16` (24,64,376,376)、`img-sonoma-32` (24,456,188,188)、`img-native` (232,456,240,160)、`img-preview` (424,64,357,357)；图片通过 `img(Arc<RenderImage>).size_full()` 绘制，不传任何过滤参数，让 gpui 默认采样处理缩放。
- 六行字体区域（左 500、顶 440 起每 26px、宽 376）：第 1 行默认 16px `中文界面 默认 Aa 123`；第 2 行 `PingFang SC` 16px `中文界面 PingFang SC 冬天的雪`；第 3 行 `Slidechunfeng`（请求 `春风楷`）16px `中文界面 春风楷 ILCE-7M4 f/1.8 ISO100`；第 4 行 `Fredericka the Great`（请求 `FrederickatheGreat`）16px `ILCE-7M4 f/1.8 ISO100 1/125`；第 5 行 `Menlo` 16px `Menlo 0123456789 f/1.8`；第 6 行默认 28px `壹印 印框 冬天的雪`。
- 控件行 y=640：`control-slider` (24,640,176,32) gpui-kit `Slider`（0..100 值 40）、`control-switch` (240,640,60,32) `Switch`（开）、`control-select` (320,640,76,32) `Select`（显示 `JPEG`）、`control-input` (400,640,200,32) `Input`（占位 `ISO 100`）、`control-button` (640,640,80,32) `Button`（`导出`）。
- 输出：`out/compare-1x.png`（900×730）、`out/compare-2x.png`（1800×1460，`simulate_window_scale_factor_change(2.0)`）、`out/compare-tree.json`。gpui 未提供图片缩放质量选项，因此不生成 `compare-hq-1x.png`（报告在此说明；rune 有 `ImageFilter::Nearest/Linear`，见下）。
- 无头渲染的 `compare-1x.png` 与 `compare-2x.png` 分辨率经 `sips` 验证分别为 900×730、1800×1460；`compare-tree.json` 中全部 19 个区域的 bounds 与规格核对（`verify` 脚本输出 `mismatches(>1px): []`）。

### 8.2 rune 侧（`probes/rune-probe/src/bin/compare.rs`）

- 同样的 900×730 纯白画布与坐标；标题栏、四张图、六行字体、五个控件（rune-kit `Slider`、`Switch`、`Select` 显示 `JPEG`、`TextInput` 占位 `ISO 100`、`Button` `导出`）。图片用 `probe_raster` + `raster_rgba_contain` 解码为 `Pixels::from_rgba`，元素用 `El::size(...).pixels(&pixels)` 默认缩放；字体用 `tx.add_font` 运行时加载两款字体并 `Box::leak` 成 `&'static str` 交给 `Family::Named`。
- 输出：`out/compare-1x.png`（900×730）、`out/compare-2x.png`（1800×1460，`--scale 2`）、`out/compare-hq-1x.png`（900×730，`--scene hq` 显式 `ImageFilter::Linear`）、`out/compare-tree.json`。rune 的质量选项只有 `ImageFilter::Linear`（默认，双线性 + 预过滤 mip）与 `Nearest`；最高质量设为 `Linear`，与默认相同，所以 `compare-hq-1x.png` 与 `compare-1x.png` 像素一致（大小同为 406186 字节）。
- 字体实际族：第 1/6 行树记录 `Hiragino Sans GB`（中文回退）+ `Inter`（拉丁）；第 3 行 `Slidechunfeng`；第 4 行 `Fredericka the Great`；第 5 行 `Menlo`；第 2 行树记录请求名 `PingFang SC`，但实际回退到 sans 槽（`Inter` + `Hiragino Sans GB`），不会出现方块。
- `compare-tree.json` 全部 19 个区域 bounds 与规格核对通过（`mismatches(>1px): []`）。原始 rune 树保留在 `out/compare-rune-raw-1x.json` 与 `out/compare-rune-raw-hq-1x.json`，整理脚本在 `probes/rune-probe/scripts/compare_tree.py`。

### 8.3 两框架图片/文字目检结论

- 两框架 `compare-1x.png` 都正确显示四张图片（sonoma 大图与 1/32 缩略图、native 原尺寸、3576 预览缩略图）、六行中英文字体行与底部控件；无缺字或方块。
- 文字外观：gpui 默认使用系统 UI 字体（SF Pro + PingFang 回退）并在 16/28px 下笔画略粗、字距与 rune 略有不同；rune 默认 Inter + Hiragino Sans GB，第 3 行春风楷和第 4 行 Fredericka the Great 在两框架上都能辨认；gpui 的春风楷族名为 `Slidechunfeng`，rune 也加载到同一族名（name 表英文族名），两边第 3 行一致。
- 抗锯齿：gpui 为灰度（Grayscale），rune macOS 默认 `FontSmoothing::On` 为 CoreGraphics 灰度 + font smoothing 膨胀；两边默认均无 LCD 亚像素；文字定位按各自框架默认（gpui 走 CoreText 行布局，rune 走自己的 shaping/pen 定位）。
- 颜色：修复 gpui `RenderImage` BGRA 字节序后两边素材主色调一致，但缩小后的清晰度与边缘细节仍有差异（rune 与 gpui 默认采样器/预过滤不同；见各自 `compare-1x.png`、`compare-2x.png` 供评审人目检）。

## 9. 无头能力逐项对比（gpui vs rune）

| 能力 | gpui 0.3.0 / gpui-kit 1.0.0 | rune（T1b rev `ef68f8bd…`） |
|---|---|---|
| 无头 PNG 快照 | 支持：`HeadlessAppContext::with_platform(..., || gpui_platform::current_headless_renderer())` + `Window::render_to_image()`；macOS Metal 离屏；普通 `#[gpui::test]`/`VisualTestContext` 无渲染器 | 支持：`--snap`；自带无头渲染/GPU 初始化 |
| 元素树 | `Window::debug_a11y_tree_json()` 给 role/label/value/element_id/view/source_location（**不含 bounds**）；bounds 另用 `VisualTestContext::debug_bounds(&'static str)`，只在 debug 构建 + `test-support` 记录 | `--tree` 直接输出带 `rect`/`path`/`key`/`text`/`textStyle`/`role` 的完整元素树与 accessibility 树 |
| 输入脚本 | `VisualTestContext::{simulate_click, simulate_mouse_*, simulate_keystrokes, simulate_input}` + `gpui-kit TestWindowExt::{click, input, press, render_frame}`；`input` 逐字符发送带 `key_char` 合成按键，不走原生 IME | JSON script：tap/type/key/drop_files/file-dialog 等；当前 T1b 已验证 ASCII+中文与点击 |
| 拖放注入 | 支持：`VisualTestContext::simulate_event(FileDropEvent::Entered/Pending/Submit/Ended)`，`ExternalPaths` 由平台输入进入 on_drop；真实文件管理器仍待人工 | 支持：脚本 `drop_files` 走 `on_drop_files` 回调；真实拖入仍待人工 |
| 文件对话框脚本 | 支持：`TestAppContext::simulate_path_prompt_response(|options| Option<Vec<PathBuf>>)` 在测试平台替换 `prompt_for_paths` 结果；`did_prompt_for_paths()` 可断言调用 | 支持：脚本 `file-dialog` 注入结果 |
| 原生输入法候选窗 | 不覆盖（gpui 文档明示输入模拟不走原生输入）；待人工 | 待人工 |
| 缩放因子 2 出图 | 支持：`simulate_window_scale_factor_change(2.0)` → 1800×1460；需注意测试窗口默认就是 2.0，1x 要显式设 1.0 | 支持：`--scale 2` → 1800×1460 |
| 图片缩放质量选项 | 未暴露过滤参数；只有默认采样路径，故无 `compare-hq-1x.png` | `ImageFilter::Linear`（默认）/`Nearest`；`-hq` 用 Linear |
| 真实窗口装饰/标题栏 | 支持 `WindowOptions.titlebar: None`、`app_owns_titlebar_drag`、`Window::start_window_move/minimize_window/remove_window`；需真实窗口人工验证 | T1b 用 `WindowOptions::borderless(true)`、`window_drag()`、`minimize()`/`close_window()` |

## 10. 待人工验证项与步骤

1. **M3 真实窗口（标题栏、拖拽、最小化、关闭）**：在 `probes/gpui-probe/` 运行 `./target/debug/gpui-probe --mode real-window`（不要求无头；本次自动化没有运行该模式以免打开可见窗口）。确认窗口约 900×730、无系统装饰；按住自绘标题栏空白处拖动可移动窗口；点右上角 `-` 最小化窗口；点 `x` 后窗口关闭（若进程仍驻留，记录实际退出行为）。
2. **M4/M5 中文与自定义字体目检**：打开 `out/default.png` 与 `out/dark.png`，确认标题「阴音 gpui 能力探针」、左列中文标签与右列提示均无方块/缺字；确认 `ILCE-7M4 f/1.8 ISO100 春风楷` 一行中文为手写体、拉丁与数字为同一族；打开 `out/overlays.png` 确认 Dialog/Popover/Tooltip/ColorPicker 面板文字可读。
3. **M6 原生输入法与文本输入**：在真实窗口模式点击输入框，用系统中文输入法（如拼音）输入中文，确认候选窗出现、回车/选词后文本进入输入框；再按回车确认状态行显示「已提交：…」。合成的无头输入脚本已验证 Unicode 路径，但不经过原生 IME 候选窗。
4. **M7 真实文件拖入**：在真实窗口模式下从 Finder 拖 2 个文件到「把文件拖到这里」区域，确认「拖入的文件（2 个）」及路径文本出现；拖出窗口再拖回应保持列表更新。
5. **M8 原生文件对话框**：在真实窗口模式下点击「打开文件（多选）」，确认弹出 macOS 原生打开面板；按住 ⌘ 多选 2–3 个文件确认路径出现在「对话框选中的文件」；再点一次并取消，确认显示「已取消打开文件对话框」。
6. **M10 控件交互**（可选）：点击 Switch 切换开关、拖动 Slider 看数值状态、打开 Select 选择「人像/风光」、点击 Accordion 折叠/展开、点击「打开 Popover」与「打开 Dialog」观察关闭行为；本任务无头脚本已覆盖 Switch 点击、文件对话框、拖放、Popover 点击，Dialog/Popover/Tooltip/ColorPicker 已在 `out/overlays.png` 可见。

## 11. 对用 gpui 做 yiyin 正式 GUI 的判断：最大的三个风险

1. **版本与生态仍处于快速变动期，锁定成本高**：gpui 刚从 Zed 拆成独立库并发布 0.3.0（2026-12-09），gpui-kit 1.0.0（2026-12-14）是极新的组件层；源码里已经存在 `gpui-pre` 兼容层与实验性 `gpui-fast` 可选引擎，`TESTING.md` 还写着 0.3.8 的说明而 Cargo 锁的是 0.3.0。组件 API（inputs、Dialog、Popover、Theme、Root/WindowExt）与内部 crate（gpui-base/gpui-component）边界可能继续变动；yiyin 正式 GUI 若依赖大量 gpui-kit 组件，未来升级/修复 bug 可能需要跟上游源码和文档不同步做适配，维护成本高。
2. **构建体量与迭代成本显著高于 rune 目标**：gpui 侧依赖图大（Cargo.lock 853 个包，debug 构建依赖编译 11 分钟、链接 141 MB debug 二进制约 10 分钟、debug `target` 已 3.7 GB；release 体积与时间见 §5），且强依赖 macOS Metal/objc2/CoreText 与大量平台 crate。对 16 GB 内存的开发机与 CI 来说，一次全量构建/链接就可能数十分钟并触发内存交换；正式 GUI 功能增长后二进制、启动时间和链接耗时都会继续放大，需要在缓存、拆分工作区、发布产物体积与跨平台构建策略上提前投入。
3. **无头自动化覆盖是“部分可测”，原生 UX 与跨平台仍未验证**：gpui 的无头模式能出 PNG、能模拟键盘/鼠标、合成 FileDropEvent、替换文件对话框结果，但 a11y 树不含 bounds（需 debug 构建 + 手工 `debug_selector`）、静态文本在 a11y 树中不可见，原生拖拽/NSOpenPanel/IME 候选窗/窗口拖拽最小化关闭都必须真人验证；而 yiyin 的核心交互（照片拖入、原生文件选择、中文输入法、文件队列与图像缩略图）正是这些未覆盖路径。若选 gpui，需要为关键 UI 自建测试钩子（`accessibility_id`/`debug_selector`/状态快照）并把原生路径纳入人工回归，同时补齐 Linux/Windows 的无头渲染与字体回退验证。

---

（本报告中的性能数字、构建日志和验证结论均来自本次实际运行；未运行的项已在文中标注「待人工验证」。）
