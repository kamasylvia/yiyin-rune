//! 可搜索字体选择器：内置 + 用户 + 全部系统族。首页「字体」、设置页「默认字体」、
//! 模板/字段对话框共用。对话框里触发器在面板内、弹层要挂到面板之后（`trigger` + `overlay`
//! 分离构造）；页面内直接 `build`。

use rune::El;
use rune_kit::{Combobox, ComboboxOption, ComboboxState, Kit};

use crate::app::State;
use crate::settings_model::font_picker_options;

/// 对话框首项「跟随默认」的选项 id。
pub const FOLLOW_DEFAULT: &str = "跟随默认";

/// 一处字体选择器的规格；`state` / `access` 指向该选择器自己的 [`ComboboxState`]。
pub struct FontPickerSpec<'a> {
    /// 控件 key（触发器为 `{key}-trigger`）。
    pub key: &'static str,
    /// 可访问 label。
    pub label: &'static str,
    /// 首项「跟随默认」（模板 / 字段对话框用）。
    pub follow_default: bool,
    /// 当前族名；空串 = 跟随默认。
    pub current: &'a str,
    /// 该选择器的状态（只读引用，给触发器/弹层）。
    pub state: &'a ComboboxState,
    /// 同一状态的读写入口（事件回调用）。
    pub access: fn(&mut State) -> &mut ComboboxState,
    /// 选中回调：`None` = 跟随默认，`Some(family)` 为族名。
    pub on_choose: fn(&mut State, Option<&str>),
}

fn options(s: &State, follow_default: bool) -> Vec<ComboboxOption> {
    let mut options = Vec::new();
    if follow_default {
        options.push(ComboboxOption::new(FOLLOW_DEFAULT, FOLLOW_DEFAULT).detail("继承默认字体"));
    }
    options.extend(font_picker_options(
        s.system_fonts.as_deref().unwrap_or(&[]),
    ));
    options
}

fn builder(s: &State, spec: &FontPickerSpec<'_>) -> Combobox<State> {
    let current = if spec.current.trim().is_empty() {
        FOLLOW_DEFAULT
    } else {
        spec.current
    };
    let on_choose = spec.on_choose;
    Combobox::new(
        spec.key,
        spec.state,
        &options(s, spec.follow_default),
        spec.access,
    )
    .label(spec.label)
    .current(Some(current))
    .current_label(Some(current))
    .placeholder("选择字体")
    .search_placeholder("搜索字体名…")
    .search_label("搜索字体")
    .empty_message("没有匹配的字体")
    .fill()
    .match_trigger_width()
    .menu_min_width(280.0)
    .max_height(320.0)
    .on_choose(move |s: &mut State, id: &str, _tx| {
        on_choose(s, (id != FOLLOW_DEFAULT).then_some(id));
    })
}

/// 只构造触发器（对话框面板内用）。
pub fn trigger(s: &State, k: &Kit, spec: &FontPickerSpec<'_>) -> El {
    builder(s, spec).build_trigger(k)
}

/// 展开中时把弹层挂到图层末尾（必须在对话框面板之后调用）。
pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>, spec: &FontPickerSpec<'_>) {
    if spec.state.is_open() {
        builder(s, spec).build_overlay(k, layer);
    }
}

/// 触发器 + 弹层一次挂好（页面内用）。
pub fn build(s: &State, k: &Kit, layer: &mut Vec<El>, spec: &FontPickerSpec<'_>) -> El {
    builder(s, spec).build(k, layer)
}
