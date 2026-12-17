# T1b rune 可行性探针 — 实施报告

固定 rev：`ef68f8bd65015466e4592123b2da3eae6c025ef7`（`anomalyco/rune` `dev`，2026-12-16）。
本报告位于 `probes/rune-probe/REPORT.md`，与 `.work/rust-migration/tasks/T1b/omp-report.md` 内容相同。

## 0. 结论摘要（M1–M10）

| 编号 | 能力 | 结论 | 证据位置 |
|---|---|---|---|
| M1 | 构建 | **通过** | `cargo build --release` 退出码 0，最终无编译警告；`target/release/rune-probe` 48,505,968 B |
| M2 | 无头快照 | **通过** | `out/default.png`、`out/dark.png`、`out/overlays.png`、`out/tree.json`、`out/tree-after-input.json`、`out/tree-after-script.json`、`scripts/input.json`、`scripts/interact.json` |
| M3 | 窗口 | **实现到位；窗口实际行为待人工验证**（无头只能验证 900×730 视口与标题栏按钮元素树） | `src/main.rs`（`AppSpec` 尺寸 900×730、`WindowOptions::default().borderless(true)`）、`src/titlebar.rs`（`.window_drag()`、`-`/`x` 按钮绑定 `Tx::minimize`/`Tx::close_window`）、`out/tree.json` 中 `titlebar`/`titlebar-minimize`/`titlebar-close` |
| M4 | 中文界面 | **通过** | `out/default.png`、`out/dark.png` 目检：标题栏与正文中文无方块/缺字；`out/tree.json` 中 `titlebar-title`=“阴音 Rune 能力探针” |
| M5 | 自定义字体 | **通过** | `src/main.rs::poll/load_font` 运行时读 `../../web/assets/font/春风楷.ttf`；`out/tree.json` 中 `font-note`=“字体：../../web/assets/font/春风楷.ttf → 字体族 \"Slidechunfeng\"”，`font-sample`=“ILCE-7M4 f/1.8 ISO100 春风楷”；`out/default.png` 肉眼可见手写体混排行 |
| M6 | 文本输入 | **通过** | `scripts/input.json` 输入 `Hello 123 中文输入` 并回车；`out/tree-after-input.json` 中 `text-input/value/input` 的 `value`=“Hello 123 中文输入”，`submitted`=“已提交：Hello 123 中文输入” |
| M7 | 拖拽文件 | **通过（无头脚本注入）；真实文件管理器拖放待人工验证** | `src/ui.rs` 中 `drop-zone.on_drop_files(...)`；`scripts/interact.json` 的 `drop_files` 步；`out/tree-after-script.json` 中 `dropped-summary`=“拖入的文件（2 个）”、`dropped-path-0/1` 两条路径 |
| M8 | 文件对话框 | **通过（无头脚本注入）；真实原生面板待人工验证** | `src/ui.rs` 中 `Tx::open_files(FileDialogOptions { .. }, ..)`；`scripts/interact.json` 的 `tap open-files` + `file-dialog` 步；`out/tree-after-script.json` 中 `picked-summary`=“对话框选中的文件（3 个）”、`picked-path-0/1/2` 三条路径 |
| M9 | ColorPicker | **通过** | `src/ui.rs` 中 `rune_kit::ColorPicker` + `hex_field`；`out/tree.json` 中 `square` 值 “Saturation 72%, brightness 95%”、`hue` 值 “210°”、Hex 输入框 `value`=“#449bf2”；`out/default.png` 可见色板 |
| M10 | 常用控件 | **通过** | 默认场景：`out/default.png`、`out/dark.png`；`out/tree.json` 中 `exposure-slider`(“40”)、`switch`(checked)、`select`(“标准”)、`accordion`（基础/高级两项）；浮层场景：`out/overlays.png`、`out/popover.png`、`out/tooltip.png`、`out/dialog.png`、`out/tree-overlays.json` 中 `probe-popover-content` / `probe-tooltip-tooltip` / `probe-dialog-dialog`（Dialog 为非模态，包围盒非零） |

M7/M8 的结论依据是 rune 自带的可脚本化注入（`drop_files` 与 `file-dialog` 事件脚本步骤，经真实回调路径 `El::on_drop_files` / `Tx::open_files` 触发），而不是伪造状态；真实鼠标拖拽与原生 `NSOpenPanel` 仍需人工按 §6 步骤确认。

## 1. 包布局与隔离

- 探针包：`probes/rune-probe/`，独立 Cargo workspace（`Cargo.toml` 内写空 `[workspace]` 表），未加入仓库根 workspace。
- `cargo metadata --no-deps --format-version 1` 实测输出：
  `workspace_root: /Volumes/UNITEK/Documents/Development/yiyin/probes/rune-probe`，
  `workspace_members: ["path+file:///.../probes/rune-probe#0.1.0"]`。
- 文件清单：
  - `Cargo.toml`、`Cargo.lock`
  - `src/main.rs`（142 行：状态、`poll`/`load_font`、入口）
  - `src/ui.rs`（381 行：左右两列与视图/场景）
  - `src/titlebar.rs`（60 行：自绘标题栏）
  - `scripts/input.json`、`scripts/interact.json`
  - `out/`：见 §0，共 9 张 PNG + 5 份元素树 JSON
- 本任务未执行任何 git 提交/推送/分支操作。
- `probes/.rune-src/` 按任务书用 `git clone --filter=blob:none --no-checkout` 克隆后 sparse-checkout 读取，额外只加了 `crates/rune/src/`、`crates/rune-kit/src/`、`crates/rune-kit-core/src/`、`crates/rune-edit/src/`、`themes/opencode/src/` 读源码，未在其中运行任何构建或脚本。
- 说明：`.gitignore` 第 2 行有一条裸 `out` 规则，因此 `out/` 下所有证据文件被 git 忽略（`git check-ignore -v probes/rune-probe/out/default.png` 命中 `.gitignore:2:out`）。按任务书硬约束未改 `.gitignore`；证据文件在磁盘上齐全，若需入库需由评审人另行调整忽略规则（例如加 `!probes/rune-probe/out/`）。
- `probes/rune-probe/Cargo.lock` 共 27 处 `anomalyco/rune` 来源，全部为 `git+https://github.com/anomalyco/rune?rev=ef68f8bd65015466e4592123b2da3eae6c025ef7#ef68f8bd65015466e4592123b2da3eae6c025ef7`（`cargo metadata` 校验 rev 集合只有该一个值）。探针命令全部在 `probes/rune-probe` 目录内执行；仓库根 `Cargo.lock` 中 `anomalyco/rune` 命中数为 0（探针未改动根 workspace 的依赖解析）。

## 2. 该 rev 的依赖写法与系统前置条件

按该 rev 根 `README.md` 与 `crates/rune/README.md` 的「Depending on Rune」：pin `dev` rev，Rune 不 vendored crate，也不需要 `[patch.crates-io]`。实际 `probes/rune-probe/Cargo.toml`：

```toml
[package]
name = "rune-probe"
version = "0.1.0"
edition = "2024"
publish = false

# 探针是独立 Cargo workspace，避免被仓库根 workspace 吞并
[workspace]

[dependencies]
rune = { git = "https://github.com/anomalyco/rune", rev = "ef68f8bd65015466e4592123b2da3eae6c025ef7", features = ["tooling", "native-file-dialog"] }
rune-kit = { git = "https://github.com/anomalyco/rune", rev = "ef68f8bd65015466e4592123b2da3eae6c025ef7", default-features = false }
```

要点：

- 两个 rune 家族依赖使用**同一个 git URL + 同一个 rev**；`Cargo.lock` 中所有 `rune-*` 与 `procwatch` 共 27 个 git 包均锁定到该 rev。
- release 构建必须显式开 `rune` 的 `tooling` feature 才有 `--snap`/`--tree`/`--script`（该 rev 文档与源码均写明：debug 默认带无头旗标，release 需 `features = ["tooling"]`）。
- 原生文件对话框需要 `rune` 的 `native-file-dialog` feature（macOS 走 AppKit `NSOpenPanel`，Linux 走 `rune-dbus` 的 XDG portal，Windows 走 `IFileDialog`）。
- `rune-kit` 用 `default-features = false`：避免默认的 `syntax`/`studio`（`rune-highlights`、代码编辑器等）进入依赖图；`Slider`、`Switch`、`Select`、`Dialog`、`Popover`、`Tooltip`、`Accordion`、`ColorPicker`、`TextInput`、`Button` 等核心组件仍由 `rune-kit-core` 导出。

系统前置条件（本机实测与 README 记载）：

- 本机：macOS 27.3.0 arm64，rustc 1.100.1（仓库根 `rust-toolchain.toml` 指定 channel `1.100.1`，`rustup toolchain list` 已安装 `1.100.1-aarch64-apple-darwin`），Rust edition 2024。macOS 上无需额外系统库，仅需 Xcode CLT 链接器与网络（GitHub git 依赖 + crates.io）。本探针冷构建共拉取 118 个依赖包（`cargo metadata`：119 个 package = 1 探针 + 27 rune 家族 git 包 + 91 crates.io 包）。
- Linux：按该 rev README，运行时/构建需 `libxkbcommon0`、`libwayland-client0`（X11/Xvfb 或软件 Vulkan 还需 `libxkbcommon-x11-0` 与 `mesa-vulkan-drivers`）；`--snap` 无头运行不需要 display server。
- Windows：MSVC 工具链只需 VS C++ build tools；GNU 工具链还需 MinGW-w64 binutils（`dlltool`）。本机未验证 Linux/Windows。

## 3. 逐项实现方式与对应 API（照抄源码名）

### M1 构建

- `cargo build --release`（release profile，edition 2024），退出码 0、无编译警告。

### M2 无头快照 / 元素树 / 输入脚本

- 应用以 `App::new(spec).run()` 启动，`AppSpec` 提供 `view` 与 `scenes`；release 依赖开启 `rune` 的 `tooling` feature。
- 使用到的无头旗标（该 rev 源码 `crates/rune/src/tooling/flags.rs` / `args.rs` 为准）：
  - `--snap PATH`：在 `--at` 时刻（默认 0 秒）离屏渲染 PNG；
  - `--tree PATH`：导出含 `accessibility`（WAI-ARIA 风格节点：`key`/`role`/`name`/`value`/`states`/`bounds`）与 `elements`（含布局矩形/绘制信息）的 JSON；
  - `--script PATH.json`：回放带时间戳的输入脚本（也支持 `--frames N`）；
  - `--scene NAME`：应用 `AppSpec::scenes` 中命名场景；
  - `--theme light|dark`：设置无头环境 `Env.system_dark`。
- 应用定义 5 个场景：`default`、`popover`、`tooltip`、`dialog`、`overlays`。

### M3 窗口

- 入口：`AppSpec::new("阴音 Rune 能力探针", (900.0, 730.0), State::default, view)`，`App::new(spec).window_options(WindowOptions::default().borderless(true)).run()`。
- 无系统装饰：`WindowOptions::borderless(true)`（该 rev `crates/rune/src/window/spec/options.rs` 文档：无 OS 装饰的裸窗口）。
- 自绘标题栏（`src/titlebar.rs`）：`row().key("titlebar").h(44.0).fill(t.layer_01).border(1.0, t.border_base).window_drag()`；拖拽区用 `El::window_drag()`。
- 两个自绘按钮由 `el().key(..).role("button").label(..).focusable(true).cursor(Cursor::Pointer) ... .on_press(fn(&mut State, &mut Tx))` 构造：
  - `titlebar-minimize`（显示 `-`，label “最小化”）→ `Tx::minimize()`；
  - `titlebar-close`（显示 `x`，label “关闭”）→ `Tx::close_window()`。
- 无头验证到的部分：`out/tree.json` 的 `viewport` 为 `[900, 730]`，元素树含 `titlebar`、`titlebar-title`、`titlebar-minimize`（role button，name 最小化）、`titlebar-close`（role button，name 关闭）及对应 `bounds`（[820,7,30,30] / [856,7,30,30]）。
- 无头 `--script` 点击 `titlebar-close`/`titlebar-minimize` 不会终止无头回放（仍按 `--frames` 跑完），因此真实窗口的无边框外观、拖拽、最小化、关闭退出列入 §6 待人工验证。

### M4 中文界面

- 主题：`Kit::neutral(cx.system_dark())`，随 `--theme light|dark` 切换；文字统一用 `text("中文文案").key(..).font(k.ty.*).color(k.c.*)`。
- 标题栏标题 “阴音 Rune 能力探针”、左右列标题、输入框 placeholder、ColorPicker/Slider/Switch/Select/Accordion 标签、按钮与状态文案全部为中文。
- `out/default.png`（浅色）与 `out/dark.png`（深色）目检无方块或缺字。

### M5 自定义字体（运行时按文件路径加载）

- `AppSpec::poll: Option<fn(&mut State, f64, &mut Tx) -> bool>` 在每帧开始运行；第一帧调用 `load_font(tx)`：
  1. 按 `FONT_CANDIDATES`（`web/assets/font/春风楷.ttf`、`../../web/assets/font/春风楷.ttf`、`../../../web/assets/font/春风楷.ttf`）在 `std::path::Path::is_file` 上找到实际文件（在 `probes/rune-probe/` 运行时命中 `../../web/assets/font/春风楷.ttf`）；
  2. `std::fs::read(path)` 读字节；
  3. `Tx::add_font(bytes) -> Vec<String>` 注册到进程级字体集合，返回家族名 `Slidechunfeng`（来自字体文件本身）；
  4. `Tx::set_font_families(format!("{family}, Inter"), "ui-monospace")` 把运行时字体放到 sans 槽首位。
- 混排行：`TextStyle::new(24.0, 600.0).family(Family::Sans)`（因为 `Family::Named` 只接受 `&'static str`，运行时返回的 `String` 不能直接放进 `Named`），文本 `"ILCE-7M4 f/1.8 ISO100 春风楷"`，元素 key `font-sample`。
- 证据：`out/tree.json` 的 `font-note` 与 `font-sample`；`out/default.png` 中该行与全界面中文均以手写楷体渲染。

### M6 文本输入

- 状态：`rune::TextEdit::new("")`；界面：`rune_kit::TextInput::new(&s.input).label("标签文本").placeholder("输入 ASCII 或中文，然后回车").width(Some(340.0)).on_edit(|s: &mut State| &mut s.input).on_submit(|s: &mut State, _tx| s.submitted = Some(s.input.text.clone())).build(&k).key("text-input")`。
- 脚本（`scripts/input.json`）：`{"type":"tap","key":"text-input/value/input"}` → `{"type":"type","text":"Hello 123 中文输入","every":0.02}` → `{"type":"key","name":"Enter"}`。
- 证据：`out/tree-after-input.json` 中 `text-input/value/input` 的 `value` 为 “Hello 123 中文输入”（并带 `focused` 状态），`submitted` 为 “已提交：Hello 123 中文输入”。`out/after-input.png` 也显示输入内容。

### M7 拖拽文件

- 代码：拖拽区 `col().key("drop-zone")...on_drop_files(|s: &mut State, files: &[std::path::PathBuf], _tx: &mut Tx| { s.dropped.clear(); s.dropped.extend(files.iter().cloned()); })`（`El::on_drop_files`）。
- 可脚本化注入：该 rev 支持脚本步骤 `{"drop_files": {"paths": [...], "key": "drop-zone"}}`（及 `drag_files` 分离的悬停步骤，源码 `crates/rune/src/tooling/script.rs::parse_files` 解析为 `Kind::Files(FileStep::Hover/Drop)`，投递到 key 指向的元素）。已在 `scripts/interact.json` 实际验证：
  `{"t": 0.90, "drop_files": {"paths": ["/tmp/from-finder/photo-01.jpg", "/tmp/from-finder/notes.txt"], "key": "drop-zone"}}`
- 证据：`out/tree-after-script.json` 中 `dropped-summary`=“拖入的文件（2 个）”，`dropped-path-0`=“/tmp/from-finder/photo-01.jpg”，`dropped-path-1`=“/tmp/from-finder/notes.txt”；`out/after-script.png` 可见列表。
- 真实文件管理器拖放（Finder 鼠标拖入）列入 §6 待人工验证。

### M8 文件对话框

- 代码：按钮 `open-files` 的 `on_press(|_s: &mut State, tx: &mut Tx| ...)` 中调用
  `tx.open_files(FileDialogOptions { title: "选择多个文件".to_owned(), ..Default::default() }, |s: &mut State, result, _tx| match result { Ok(Some(files)) => { s.picked = files; ... } Ok(None) => ..., Err(e) => ... })`（回调结果类型是 `Result<Option<Vec<PathBuf>>, _>`，多选由该 API 支持）。
- 可脚本化注入：`{"type":"tap","key":"open-files"}` 触发打开请求，随后 `{"type":"file-dialog","paths":["/tmp/picked/a.raw","/tmp/picked/b.nef","/tmp/picked/说明.txt"]}` 模拟用户选中多个文件（另有 `file-dialog-cancel` 模拟取消）。已在 `scripts/interact.json` 实际验证。
- 证据：`out/tree-after-script.json` 中 `picked-summary`=“对话框选中的文件（3 个）”，`picked-path-0/1/2` 三条路径；`out/after-script.png` 可见列表。
- 真实 `NSOpenPanel`（多选）列入 §6 待人工验证。

### M9 ColorPicker

- 状态：`Hsv::new(210.0, 0.72, 0.95)` 作为当前颜色，`ColorPicker::sync_hex(&mut hex_edit, color)` 初始化 Hex 编辑模型。
- 代码：`rune_kit::ColorPicker::new(s.color).label("强调色 ColorPicker").size(240.0, 120.0).hex_field(&s.hex_edit, |s: &mut State| &mut s.hex_edit).on_change(|s, hsv, _tx| { s.color = hsv; ColorPicker::sync_hex(&mut s.hex_edit, hsv); }).on_commit(|s, hsv, _tx| s.color = hsv).build(&k).key("color-picker")`。
- 元素树可读出：`out/tree.json` 中 `square`（role slider，value “Saturation 72%, brightness 95%”）、`hue`（role slider，value “210°”）、Hex 输入框 `value`=“#449bf2”（键路径 `color-picker/.../hex/value/input`），以及 `color-picker` 的 `bounds`；快照中可见饱和度/明度方块、色相条、色块预览与 Hex 输入框。

### M10 常用控件

- `Slider`：`Slider::new("exposure-slider", s.slider).range(0.0..=100.0).step(1.0).label("滑块 Slider").value_text(format!("{:.0}", s.slider)).on_change(|s, v, _done| s.slider = v).build(&k).key("slider")`；树中 value “40”。
- `Switch`：`Switch::new(s.switch_on).label("开关 Switch").on_toggle(|s| s.switch_on = !s.switch_on).build(&k).key("switch")`；树中 `states: ["checked"]`。
- `Select`：`Select::new("preset-select", &PRESETS).label("预设 Select").placeholder("请选择预设").current(s.preset.as_deref()).open(s.select_open).on_toggle(...).on_close(...).on_choose(|s, v: &str, _tx| ...).build(&k, &mut layer).key("select")`；树中 `role: combo-box`，value “标准”，`states: ["collapsed"]`。
- `Accordion`：`Accordion::new().item(AccordionItem::new("基础设置 Accordion").expanded(s.accordion_first).child(...).on_toggle(...)).item(AccordionItem::new("高级设置 Accordion")...).build(&k).key("accordion")`；默认第一项展开，树与快照可见标题与展开内容。
- `Dialog`：`Dialog::new("probe-dialog", "对话框 Dialog").description("...").modal(false).width(360.0).fit().open(s.dialog_open).on_close(...).child(...).build(&k, &mut layer)`。
- `Popover`：`Popover::new("probe-popover").trigger(text("打开 Popover")...).title("弹出层 Popover").description("...").child(text("Popover 内容：中文文案")...).open(s.popover_open).on_close(...).build(&k, &mut layer)`，返回值（锚点元素）再挂 `.on_press` 切换状态。
- `Tooltip`：`Tooltip::new("probe-tooltip").trigger(text("悬停显示 Tooltip")...).text(&k, "提示 Tooltip：中文说明").open(s.tooltip_open).build(&k, &mut layer)`，返回值再挂 `.on_press` 切换状态。
- 浮层挂载：`rune_kit::root(page, layer)`（re-export 自 `rune_headless::root`）。Dialog 显式 `.modal(false)`，保证同时打开时不会裁剪/隐藏背景元素树。
- 场景：`("default", ...)`、`("popover", s.popover_open = true)`、`("tooltip", s.tooltip_open = true)`、`("dialog", s.dialog_open = true)`、`("overlays", 三者全开)`。
- 证据：默认/深色快照看 Slider/Switch/Select/Accordion；`out/popover.png`、`out/tooltip.png`、`out/dialog.png`、`out/overlays.png` 看三个浮层，`out/tree-overlays.json` 中三个浮层节点均有非零 bounds（`probe-popover-content` [407.9,352.0,200.0,91.5]、`probe-tooltip-tooltip` [550.0,352.0,144.1,22.0]、`probe-dialog-dialog` [270.0,316.5,360.0,97.0]）。

## 4. 踩到的坑

1. **Cargo 拉取 rune git 依赖失败（环境/网络，不是源码问题）**：直接 `cargo build --release` 在 `Updating git repository https://github.com/anomalyco/rune` 长时间无进展；改用 `CARGO_NET_GIT_FETCH_WITH_CLI=true cargo fetch` 后在 `fetch-pack` 阶段报 `fatal: fetch-pack: invalid index-pack output`（全历史对象传输被网络截断）。本机代理已在运行（`px --status`：xray PID 20391），代理下 `codeload.github.com` 下载速度约 2.8 MB/s。解决办法：在 Cargo 缓存裸库 `/Volumes/UNITEK/.cargo/git/db/rune-c9b805e9ed8a3730` 内手工做单提交浅取 `git fetch --no-tags --depth 1 https://github.com/anomalyco/rune ef68f8bd65015466e4592123b2da3eae6c025ef7`（113 MB），之后 `cargo metadata` 正常解析、生成 `Cargo.lock`（这一步耗时约 64 秒，并首次把 checkout 复制到 `checkouts/rune-c9b805e9ed8a3730/ef68f8b`），随后 `cargo build --release` 正常。未启动/停止代理（进入任务时 xray 已在运行，按约定只停自己开的，故未执行 `px --up`/`px --stop`）。

2. **根 workspace 嵌套包冲突（任务书已预告）**：仓库根 `Cargo.toml` 是 `members = ["crates/*"]` 的 workspace；在 `probes/rune-probe/Cargo.toml` 写空 `[workspace]` 后，`cargo metadata --no-deps` 的 `workspace_root` 正确指向 `.../probes/rune-probe`，不再报「believes it's in a workspace when it's not」。

3. **release 版无头能力要显式开 feature**：`rune` 的 `tooling` feature 在 release 默认关闭（README「Agent tooling」与 `crates/rune/Cargo.toml` 注释都写明）；不开时 release 二进制不解析 `--snap/--tree/--script`。加 `features = ["tooling", "native-file-dialog"]` 后解决。`native-file-dialog` 同时启用 `dbus` 依赖（Linux portal 用；macOS 构建也无害）。

4. **`Family::Named` 的静态生命周期限制（文档与源码细节不一致）**：README 的「Depending on Rune」提到用 `Family::Named` 选择运行时注册的字体族，但该 rev 源码里 `rune_core::tok::Family::Named(&'static str)` 只能收字面量；`Tx::add_font(bytes)` 返回的 `Vec<String>` 家族名无法直接构造 `Family::Named`。改用 `Tx::set_font_families(format!("{family}, Inter"), "ui-monospace")` 写全局 sans 槽，再用 `Family::Sans` 渲染混排行。家族名实测为 `Slidechunfeng`（不是文件名“春风楷”）。

5. **脚本格式易错点（实测）**：
   - 输入字符串事件类型是 `"type": "type"`（`{"t":0.25,"type":"type","text":"...","every":0.02}`），写成 `"type":"text"` 会报 `unknown event type text`；
   - 回车键名是 `"Enter"`（DOM 命名），写 `"Return"` 会报 `unknown key Return`；
   - `"focus_key": "text-input/value/input"` 在这个 rev 的无头回放里没能让内层输入框进入可打字状态（类型后 value 仍为空）；改成 `"type":"tap","key":"text-input/value/input"` 后成功。元素树里有两个 key 为 `input` 的元素（主 TextInput 与 ColorPicker Hex 字段），脚本必须用带 `/` 的路径后缀（源码 `live_node_matches` 支持 `key` 或 `path` 后缀）区分，否则 `input` 歧义命中第一个。
   - 无头运行不带 `--theme` 时跟随宿主系统外观（本机 macOS 是深色），生成浅色截图要显式加 `--theme light`。

6. **Popover/Tooltip 锚点 key 不能覆盖**：`Popover::build(&k, &mut layer)` / `Tooltip::build(&k, &mut layer)` 返回的触发元素本身就是带 key `{组件 key}-trigger` 的锚点包装（`probe-popover-trigger` / `probe-tooltip-trigger`）；最初在返回值上再 `.key("popover-trigger")` 覆盖后，浮层在树里仍有节点但 bounds 是 `[0,0,0,0]`、快照里完全不显示。不覆盖返回元素的 key 后，浮层正常出现（`out/popover.png`、`out/tooltip.png`、`out/tree-overlays.json` 非零 bounds）。

7. **编译警告**：首版曾有 `unused import: Color` 与 `unused variable: s` 两条 warning，已删除/改写，最终 `cargo build --release` 无 warning。

8. **链接/性能**：release 链接 48.5 MB 单文件二进制耗时很长（见 §5），没有链接错误；`target/.rustc_info.json` 在首次 metadata 阶段有一次写入失败警告（`failed to update rustc info cache`，随后正常，不影响构建）。

9. **无头无法观测真实窗口副作用**：脚本点 `titlebar-close` / `titlebar-minimize` 后，无头回放仍跑满 `--frames` 且正常产出树，无法据此判断窗口真的最小化/退出；这两项只能真窗口人工验证。

10. **平台差异**：仅在 macOS arm64 上构建与无头运行；未在 Linux/Windows 验证（README 对 Linux 运行库、Windows 工具链要求见 §2）。原生文件对话框在 macOS 是 AppKit `NSOpenPanel`（经 `native-file-dialog` feature），Linux 走 XDG desktop portal（`rune-dbus`），Windows 走 `IFileDialog`，各平台真实面板行为未验证。

## 5. 性能数据（本机实测）

| 项目 | 数值 |
|---|---|
| 冷编译总耗时（含依赖） | 约 **7 分 43 秒**：依赖编译段 `real 319.84s`（`user 853.90s`，首次编完全部 118 个依赖后探针自身报 1 个类型错误），修复后探针编译+链接 `real 143.23s`（`cargo` 报 `Finished … in 2m 21s`），两段合计约 463s |
| 改一行后的增量编译（仅探针 crate，release） | 实测波动大：`real 103.69s`（1m40s）、`real 104.41s`（1m43s）、`real 143.23s`（2m21s）、`real 180.20s`（2m56s）、`real 277.72s`（4m34s，拆分模块后的最差一次）；耗时几乎全在 release 链接，编译自身 `user` 仅约 35s |
| `target` 目录体积 | **830 MB**（`du -sh target`；全部为 `target/release` 产物，无 debug 构建） |
| 可执行文件体积 | **48,505,968 字节**（约 46.26 MiB，`target/release/rune-probe`） |
| 依赖 crate 总数（`cargo metadata`） | **119 个 package** = 1 个本地探针 + 27 个 rune 家族 git 包（含 `procwatch`）+ 91 个 crates.io 包 |
| 无头渲染开销 | 单帧 `--snap` 进程端到端数秒（gpu init 数百毫秒、首帧约 2 秒，随后写 PNG）；`--script` 120–140 帧约 3 秒（含首帧 2 秒） |
| 无头元素树 | `out/tree.json` 约 80 KB，70–104 个布局节点，无 `warnings` 字段告警 |

说明：release 数字受外置卷 I/O 与链接影响较大（同一改动不同次可能差一倍），上表如实列出各次观测值；冷编译总耗时是「依赖段 319.84s + 探针段 143.23s」两段实测相加，不是单条命令计时。

## 6. 待人工验证项与步骤

前置：已构建 `probes/rune-probe/target/release/rune-probe`（约 48.5 MB）。以下操作会打开可见窗口，本任务全程未执行（任务书硬约束：不打开可见窗口截图）。

1. **M3 窗口外观与按钮**
   1. 终端执行 `cd probes/rune-probe && ./target/release/rune-probe --theme light`。
   2. 期望：出现 900×730 窗口，**无 macOS 系统标题栏/红黄绿按钮**，顶部是自绘 44pt 标题栏，左侧文字“阴音 Rune 能力探针”，右侧 `-` 与 `x` 两个圆角按钮。
   3. 在标题栏文字区域按住拖动：窗口跟随移动（`.window_drag()` 生效）；在 `x` 按钮上按下不触发拖拽。
   4. 点 `-`：窗口最小化到 Dock；点 Dock 图标可恢复。
   5. 点 `x`：窗口关闭，进程退出（`echo $?` 为 0）。
2. **M4/M5 中文与自定义字体目检**
   1. 同一窗口（或加 `--theme dark` 再启动一次）观察：标题栏、左右列标题、所有控件标签与按钮文案均为中文且无方块/缺字；`ILCE-7M4 f/1.8 ISO100 春风楷` 一行显示为手写楷体，中文与 ASCII 同一行混排正常；右列底部“字体：…/web/assets/font/春风楷.ttf → 字体族 "Slidechunfeng"”可读。
3. **M6 文本输入**
   1. 点击输入框（placeholder“输入 ASCII 或中文，然后回车”），键入 ASCII 与中文，例如 `Hello 123 中文输入`；
   2. 按 `Enter`：下方状态行变为“已提交：Hello 123 中文输入”，输入框保留文本；再点击 `ColorPicker` 的 Hex 输入框输入 `#ff8800` 并回车，色板与 Hex 字段应同步为 `#ff8800`。
4. **M7 真实拖拽**
   1. 打开 Finder，把一个或多个文件拖到右列“把文件拖到这里”的拖拽区上方；拖放前经过时拖拽区可高亮（代码里只挂了 `on_drop_files`，拖拽经过无额外高亮属于预期）。
   2. 松手后：“拖入的文件（N 个）”计数更新，下方逐行列出文件的绝对路径；一次拖入 2 个文件应显示 2 行。
5. **M8 真实原生文件对话框**
   1. 点击“打开文件（多选）”按钮。
   2. 期望弹出 macOS 原生 `NSOpenPanel`（标题“选择多个文件”）；按住 `⌘` 选中多个文件后点“打开”。
   3. 窗口内“对话框选中的文件（N 个）”更新并列出来选路径；再次打开后点“取消”，状态行显示“已取消打开文件对话框”。
6. **M10 控件交互（可选复核）**
   1. 拖动 Slider 滑块：数值/树中对应 0..=100；点击 Switch 切换 checked；点 Select 展开下拉并选择“人像/风光”；点 Accordion 两项切换展开/收起。
   2. 点击“打开 Popover”/“悬停显示 Tooltip”/“打开 Dialog”：Popover 在触发文字下方弹出，Tooltip 在触发文字下方显示提示，Dialog 以非模态面板居中显示并可点右上角关闭；按 `Esc` 应关闭最上层浮层。
   3. 真实窗口下 Tooltip 也可以鼠标悬停在“悬停显示 Tooltip”上验证（当前实现是点击切换 `tooltip_open`，悬停自动行为未绑定）。

## 7. 用 rune 做 yiyin 正式 GUI 的判断：最大的三个风险

1. **pre-release API 高速变动，升级成本与锁定成本高**：`anomalyco/rune` 处于 pre-1.0，本次固定 rev 上已观察到 `Family::Named` 只收 `&'static str` 与文档表述不一致、脚本事件/键名细节、`AppSpec`/`WindowOptions` 字段持续扩张（`non_exhaustive`）、release 无头旗标要单独开 `tooling` feature 等；rune 家族一次锁定 27 个 git crate 同 rev，没有 crates.io semver 缓冲。yiyin 正式 GUI 若长期跟随 `dev`，每个 rev 都要重跑整套能力清单与快照回归；不跟随则可能错过 macOS/GPU 修复。

2. **构建体量与发布迭代成本偏高，依赖获取链脆弱**：本探针引入 118 个依赖包，`target` 830 MB，release 单文件 48.5 MB，冷编译约 7 分 43 秒，改一行增量编译实测 1m40s–4m34s（主要耗在 release 链接）。对桌面产品发布体积/启动包大小（后续需裁剪默认 features：media/svg/web/dbus/accessibility 等）和 CI 时长都有直接压力；同时首次 `cargo` 拉取 rune git 仓库在本机网络下失败（需手工浅取 Cargo git db 才成功），正式开发/CI 必须有 vendoring 或镜像方案。

3. **组件生态与可测试性仍在成型，边界行为需要自行兜底**：rune-kit 组件多为 pre-release 实现，部分交互/锚点约定依赖内部 key 命名（如 Popover/Tooltip 返回元素的 `{key}-trigger` 锚点不可覆盖，覆盖后静默零尺寸）；无头脚本对真实窗口副作用（最小化/关闭）、悬停 Tooltip、嵌套输入框 `focus_key` 等仍有覆盖不到或行为不一致之处；中文字体回退需要显式管理 `set_font_families`/`set_script_fallback`，而 `Family::Named` 无法使用运行时字体；Linux/Windows 平台和原生文件对话框完全未在本轮验证。这些意味着 yiyin 正式 GUI 需要预留一层自有 UI 封装与回归快照体系，而不能只按组件文档照搬。

## 8. 验收与范围边界自查

- `cargo build --release`（探针目录）退出码 0、无 warning；`cargo metadata --no-deps --format-version 1` 的 `workspace_root` = `/Volumes/UNITEK/Documents/Development/yiyin/probes/rune-probe`。
- `probes/rune-probe/Cargo.lock`：27 个 `anomalyco/rune` 包全部为 `rev=ef68f8bd65015466e4592123b2da3eae6c025ef7` / `#ef68f8bd65015466e4592123b2da3eae6c025ef7`；根 `Cargo.lock` 中 `anomalyco/rune` 0 命中（探针所有命令均在探针目录运行，未触发根 workspace 依赖变更）。
- 已生成：`out/default.png`、`out/dark.png`、`out/overlays.png`、`out/overlays-dark.png`、`out/popover.png`、`out/tooltip.png`、`out/dialog.png`、`out/after-input.png`、`out/after-script.png`、`out/tree.json`、`out/tree-dark.json`、`out/tree-overlays.json`、`out/tree-after-input.json`、`out/tree-after-script.json`，全部由最终二进制的无头命令产出（生成时间 21:35）。
- `git status --short -uall probes/` 仅列出探针新增文件：`probes/rune-probe/Cargo.lock`、`Cargo.toml`、`scripts/input.json`、`scripts/interact.json`、`src/main.rs`、`src/ui.rs`、`src/titlebar.rs`、`REPORT.md`（写本报告后）；`out/` 因根 `.gitignore` 的 `out` 规则不在 git 状态中（`git check-ignore` 已确认），文件本身在磁盘上。未改根 `Cargo.toml`、`crates/`、`electron/`、`web/`、`scripts/`、`package.json`、`.gitignore`。未执行任何 git 提交/推送。
- `.rune-src/` 在 `probes/` 下且被根 `.gitignore` 忽略（`/probes/.rune-src/`），未加入任何 workspace。
- 未执行 `rust-anything setup`，未改 MCP/skill 配置；未杀害非自己启动的进程；未开可见窗口。
