//! Home 页：左参数栏 320px + 右图片/任务区 + 底部按钮行 56px。

use rune::{El, col, row};
use rune_kit::Kit;

use crate::app::State;
use crate::theme;
use crate::ui::{media, params};

/// Home 内容区（Header 与 Footer 之间）。
pub fn home_page(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    row()
        .key("home-page")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(theme::PAGE_PX)
        .pt(10.0)
        .pb(6.0)
        .gap(theme::COLUMN_GAP)
        .child(
            col()
                .key("home-left")
                .w(theme::PARAM_W)
                .h_full()
                .min_h(0.0)
                .child(params::params_column(s, k, layer)),
        )
        .child(media::media_column(s, k))
}
