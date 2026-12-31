//! 对话框内下拉选择器的触发器/弹层分离构造：弹层在对话框面板之后挂入图层，
//! 避免被模态面板遮挡。

use rune::El;
use rune_kit::{Kit, Select, SelectAppearance};

use crate::app::State;

/// 下拉选择器规格。
pub struct SelectSpec {
    /// 控件 key（触发器为 `{key}-trigger`）。
    pub key: &'static str,
    /// 可访问 label。
    pub label: &'static str,
    /// 未选择时的占位文案。
    pub placeholder: &'static str,
    /// 选项标签。
    pub options: Vec<String>,
    /// 当前显示标签。
    pub current: Option<String>,
    /// 选中回调（仅拿到标签）。
    pub on_choose: fn(&mut State, &str),
}

fn builder(s: &State, spec: &SelectSpec) -> Select {
    let key = spec.key.to_string();
    let open = s.open_select.as_deref() == Some(spec.key);
    let choose = spec.on_choose;
    Select::new(spec.key, &spec.options)
        .label(spec.label)
        .placeholder(spec.placeholder)
        .current(spec.current.as_deref())
        .open(open)
        .on_toggle(move |s: &mut State| {
            let is_open = s.open_select.as_deref() == Some(key.as_str());
            s.open_select = if is_open { None } else { Some(key.clone()) };
        })
        .on_close(|s: &mut State| s.open_select = None)
        .on_choose(move |s: &mut State, label: &str, _tx| {
            s.open_select = None;
            choose(s, label);
        })
        .appearance(SelectAppearance::Field)
        .fill()
}

/// 构造触发器（不挂接弹层）。
pub fn trigger(s: &State, k: &Kit, spec: &SelectSpec) -> El {
    builder(s, spec).build_trigger(k)
}

/// 若该选择器当前展开，把弹层挂到图层末尾（必须在对话框面板之后调用）。
pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>, spec: &SelectSpec) {
    if s.open_select.as_deref() == Some(spec.key) {
        builder(s, spec).build_overlay(k, layer);
    }
}
