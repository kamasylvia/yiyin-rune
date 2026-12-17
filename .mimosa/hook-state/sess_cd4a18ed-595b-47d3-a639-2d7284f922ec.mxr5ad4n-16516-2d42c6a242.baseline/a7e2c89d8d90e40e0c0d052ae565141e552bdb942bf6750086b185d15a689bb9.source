//! yiyin 的 rune 可行性探针：一个独立的小应用，用来逐项打通窗口、字体、输入、拖拽、
//! 文件对话框、ColorPicker 与常用控件，并可用 rune 无头工具产出快照与元素树作为证据。
//!
//! 运行（在 `probes/rune-probe/` 目录下，仓库根目录运行亦可）：
//! - 快照：`target/release/rune-probe --snap out/default.png`
//! - 元素树：`target/release/rune-probe --tree out/tree.json`
//! - 输入脚本：`target/release/rune-probe --script scripts/input.json --frames 120 --tree out/tree-after-input.json`
//! - 深色主题：加 `--theme dark`

#![forbid(unsafe_code)]

mod titlebar;
mod ui;

use std::path::{Path, PathBuf};

use rune::{App, AppSpec, TextEdit, Tx, WindowOptions};
use rune_kit::{ColorPicker, Hsv};

/// 探针支持的下拉预设项。
pub(crate) const PRESETS: [&str; 3] = ["标准", "人像", "风光"];

/// 运行时按文件路径查找自定义字体 `web/assets/font/春风楷.ttf`。
///
/// 在 `probes/rune-probe/` 目录运行时命中第二项，在仓库根目录运行时命中第一项。
const FONT_CANDIDATES: [&str; 3] = [
    "web/assets/font/春风楷.ttf",
    "../../web/assets/font/春风楷.ttf",
    "../../../web/assets/font/春风楷.ttf",
];

/// 探针应用的全部状态。
///
/// 所有交互都集中在这里，由 rune 在每帧根据状态重算视图。
struct State {
    /// 单行输入框的编辑模型（`rune::TextEdit`）。
    input: TextEdit,
    /// 按下回车提交后记录的文本（用来证明提交路径也把值带进了状态）。
    submitted: Option<String>,
    /// 滑块当前值，范围 0..=100。
    slider: f32,
    /// 开关是否打开。
    switch_on: bool,
    /// 下拉选择框是否展开。
    select_open: bool,
    /// 下拉选择框当前选中的预设名。
    preset: Option<String>,
    /// ColorPicker 当前颜色（HSV）。
    color: Hsv,
    /// ColorPicker 内置 Hex 输入框的编辑模型（元素树里可直接读出 `#rrggbb`）。
    hex_edit: TextEdit,
    /// 从文件管理器拖入并落到拖拽区的文件路径。
    dropped: Vec<PathBuf>,
    /// 原生打开文件对话框（多选）返回的路径。
    picked: Vec<PathBuf>,
    /// 原生文件对话框的错误或取消提示。
    dialog_note: Option<String>,
    /// 非模态 Dialog 是否打开。
    dialog_open: bool,
    /// Popover 是否打开。
    popover_open: bool,
    /// Tooltip 是否打开。
    tooltip_open: bool,
    /// 手风琴第一项是否展开。
    accordion_first: bool,
    /// 手风琴第二项是否展开。
    accordion_second: bool,
    /// 字体是否已经在运行时加载过（避免每帧重复注册）。
    font_loaded: bool,
    /// 字体加载结果或失败原因（显示在界面上）。
    font_note: String,
}

impl Default for State {
    fn default() -> Self {
        let color = Hsv::new(210.0, 0.72, 0.95);
        let mut hex_edit = TextEdit::new("");
        ColorPicker::sync_hex(&mut hex_edit, color);
        Self {
            input: TextEdit::new(""),
            submitted: None,
            slider: 40.0,
            switch_on: true,
            select_open: false,
            preset: Some(PRESETS[0].to_owned()),
            color,
            hex_edit,
            dropped: Vec::new(),
            picked: Vec::new(),
            dialog_note: None,
            dialog_open: false,
            popover_open: false,
            tooltip_open: false,
            accordion_first: true,
            accordion_second: false,
            font_loaded: false,
            font_note: String::new(),
        }
    }
}

/// 每帧开始时调用：第一帧从运行时路径读取 `春风楷.ttf` 并用 `Tx::add_font` 注册，
/// 随后用 `Tx::set_font_families` 把该字体放到 sans 槽首位（CJK 字形都有来源，不依赖系统回退）。
fn poll(s: &mut State, _t: f64, tx: &mut Tx) -> bool {
    if s.font_loaded {
        return false;
    }
    s.font_loaded = true;
    match load_font(tx) {
        Ok(note) => s.font_note = note,
        Err(note) => s.font_note = note,
    }
    true
}

/// 执行一次运行时字体加载，返回可展示在界面上的中文说明。
fn load_font(tx: &mut Tx) -> Result<String, String> {
    let path = FONT_CANDIDATES
        .iter()
        .map(Path::new)
        .find(|p| p.is_file())
        .ok_or_else(|| format!("未找到字体文件：{}", FONT_CANDIDATES[0]))?;
    let bytes = std::fs::read(path).map_err(|e| format!("读取字体失败：{e}"))?;
    let families = tx.add_font(bytes);
    let Some(family) = families.first().cloned() else {
        return Err(format!("字体无法解析：{}", path.display()));
    };
    tx.set_font_families(format!("{family}, Inter"), "ui-monospace");
    Ok(format!("字体：{} → 字体族 \"{family}\"", path.display()))
}

/// 入口：900×730、无系统装饰（`WindowOptions::borderless(true)`）、自绘标题栏。
fn main() {
    let spec = AppSpec::<State> {
        scenes: ui::SCENES,
        poll: Some(poll),
        ..AppSpec::new("阴音 Rune 能力探针", (900.0, 730.0), State::default, ui::view)
    };
    App::new(spec)
        .window_options(WindowOptions::default().borderless(true))
        .run();
}
