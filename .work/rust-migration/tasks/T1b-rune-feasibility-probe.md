# T1b — rune 可行性探针

## 背景

yiyin 的 Rust 版 GUI 选定 `anomalyco/rune`。它处于 pre-release，API 变动很快，所以先做一个独立的小应用，把本项目必须依赖的能力逐项打通，再决定是否进入正式 GUI 开发。本任务是探针，不是产品代码。

固定 rev：`ef68f8bd65015466e4592123b2da3eae6c025ef7`（`dev` 分支，2026-12-16）。

## 目标

在 `probes/rune-probe/` 建一个**独立**的 Cargo 包（不加入仓库根的 workspace），用上面的 rev 依赖 `rune` 与 `rune-kit`，实现下面「必须打通的能力」清单，并用 rune 自带的无头工具产出快照与元素树作为证据。

## 硬约束

1. 所有新文件都在 `probes/rune-probe/` 下（源码、`Cargo.toml`、`Cargo.lock`、`out/`、报告）。不动 `crates/`、根 `Cargo.toml`、`electron/`、`web/`、`scripts/`、`package.json`、`.gitignore`（该忽略的 T1 已经加好）。
2. 仓库根现在是一个 Cargo workspace（`members = ["crates/*"]`，T1 建的）。探针包在它下面但不是成员，Cargo 解析时会往上找到根 workspace 并报错。解决办法：在 `probes/rune-probe/Cargo.toml` 里写一个空的 `[workspace]` 表，让它自成 workspace 根。确认办法是在探针目录里跑 `cargo metadata --no-deps --format-version 1`，输出里的 `workspace_root` 必须是 `probes/rune-probe` 自己。
3. `rune`、`rune-kit` 以及任何 rune 家族的依赖，都要用同一个 git URL 加同一个 `rev`，不要用分支名。先读该 rev 的根 `README.md` 与 `crates/rune/README.md` 的「Depending on Rune」一节，按它当时的要求写依赖（该仓库最近刚改过依赖模型，网上 cached 的资料可能过期，以该 rev 的源码为准）。
4. 读源码与示例：把仓库按该 rev 浅克隆到 `probes/.rune-src/`（`git clone --filter=blob:none --no-checkout`，再 `git sparse-checkout` 取 `README.md`、`crates/rune/README.md`、`crates/rune-kit/README.md`、`examples/hello`、`examples/settings`、`examples/drop-files`、`examples/kit-gallery`，然后 checkout 到该 rev）。不要把 `.rune-src` 加进任何 workspace。它只用来读，不要在里面运行任何构建或脚本。
5. `#![forbid(unsafe_code)]` 写在 `main.rs` 顶部。
6. 从 GitHub 拉取 git 依赖失败时，按本机约定开代理（`px --up`），任务结束前 `px --stop`；只停你自己开的。拉取成功就不要动代理。
7. 不要执行任何 git 提交或推送。
8. 快照与元素树是无头验证的依据：整个任务过程中不要打开可见窗口来截图，所有证据都来自 rune 的无头方式（真人操作项除外，那些列为待人工验证）。

## 必须打通的能力

| 编号 | 能力 | 要求 |
|---|---|---|
| M1 | 构建 | `cargo build --release` 在固定 rev 上成功 |
| M2 | 无头快照 | 应用支持 rune 的无头方式：出 PNG 快照、出元素树 JSON、执行输入脚本（具体旗标以该 rev 的 README 为准，例如 `--snap`、`--tree`、`--script`） |
| M3 | 窗口 | 900×730、无系统装饰、自绘标题栏含拖拽区、`-` 最小化与 `x` 关闭两个按钮，分别绑定最小化与退出 |
| M4 | 中文界面 | 标题栏与正文显示中文文案，默认主题下不得出现方块或缺字 |
| M5 | 自定义字体 | 运行时按文件路径加载 `web/assets/font/春风楷.ttf`，用它渲染一行中英混排，例如 `ILCE-7M4 f/1.8 ISO100 春风楷` |
| M6 | 文本输入 | 一个单行输入框。输入脚本能提交 ASCII 与中文并把值写进元素树 |
| M7 | 拖拽文件 | 接收从文件管理器拖入的文件，列出路径 |
| M8 | 文件对话框 | 调用原生打开文件对话框（可多选），把结果显示出来 |
| M9 | ColorPicker | 窗口里放 rune-kit 的 `ColorPicker`，元素树能读出当前颜色 |
| M10 | 常用控件 | 各放一个 `Slider`、`Switch`、`Select`、`Dialog`、`Popover`、`Tooltip`、`Accordion`，快照里可见 |

M7、M8 需要真人操作才能完整验证。要求是：代码实现到位；查清 rune 是否提供可脚本化的注入方式（例如无头脚本里能否注入 drop 事件或替换对话框结果），有就用并写进证据；没有就列为「待人工验证」，并写出一步一步的人工验证步骤。

## 验收清单

评审人将逐项核对：

1. `probes/rune-probe/Cargo.lock` 中所有 rune 家族依赖的 rev 都是 `ef68f8bd…`；在探针目录里 `cargo metadata --no-deps` 的 `workspace_root` 是探针自己，根 workspace 的 `Cargo.lock` 没有因此变化。
2. `cargo build --release` 成功；报告里有冷编译耗时、`target` 目录体积、依赖 crate 总数（`cargo metadata` 统计）、可执行文件体积。
3. `probes/rune-probe/out/` 下有：默认主题与深色主题各一张 PNG 快照、元素树 JSON、输入脚本执行后的元素树 JSON。评审人会打开 PNG 目检中文与自定义字体的渲染。
4. 元素树 JSON 里能找到：标题栏按钮、输入框的值、ColorPicker 的颜色值。
5. M1–M10 每项在报告里有明确结论：通过 / 待人工验证 / 失败，并附证据位置。
6. `git status --short` 中只有 `probes/` 下的新增文件与 `.gitignore` 的改动属于本任务。

## 实施报告

`probes/rune-probe/REPORT.md` 与 `.work/rust-migration/tasks/T1b/omp-report.md` 内容相同，用中文，包含：

- 该 rev 的依赖写法与需要的系统前置条件。
- 每项能力的实现方式与对应 API（函数、类型名照抄源码）。
- 踩到的坑：文档与源码不一致之处、编译警告、链接问题、平台差异。
- 性能数据：冷编译耗时、改一行后的增量编译耗时、`target` 体积、二进制体积。
- 待人工验证项的操作步骤。
- 你对用 rune 做 yiyin 正式 GUI 的判断：最大的三个风险。
