//! 壹印原生 GUI（rune）入口：解析资源/配置/台账路径、构造共享状态并启动产品窗口。
//!
//! - 产品口径与布局：见 `ui/`、`theme.rs`、`app.rs`；
//! - 渲染与自动导入 worker：见 `worker.rs`、`config_store.rs`；
//! - 无头验证只用 rune 自带 `--snap` / `--tree` / `--script`，不打开可见窗口。

#![forbid(unsafe_code)]

mod actions;
mod app;
mod assets;
mod auto_actions;
mod config_files;
mod config_store;
mod drafts;
mod fonts;
mod model;
mod settings_actions;
mod settings_model;
mod theme;
mod ui;
mod worker;

use std::time::Duration;

use rune::{App, AppSpec, WindowOptions};

use crate::assets::AssetPaths;
use crate::fonts::Fonts;
use crate::worker::WorkerShared;

fn startup_or_exit() -> config_store::Startup {
    match config_store::startup() {
        Ok(startup) => {
            for warning in &startup.warnings {
                eprintln!("配置告警：{}：{}", warning.field, warning.message);
            }
            startup
        }
        Err(error) => {
            eprintln!("壹印启动失败：{error}");
            std::process::exit(1);
        }
    }
}

fn main() {
    let startup = startup_or_exit();
    let fonts = Fonts::new(startup.fonts_dir.clone(), startup.font_map.clone());
    let assets = AssetPaths::new(startup.logos_dir.clone(), startup.static_dir.clone());
    let shared = WorkerShared::new(
        startup.ledger_path.clone(),
        fonts,
        assets,
        startup.config.auto_import.clone(),
        startup.config.clone(),
    );
    let spec = AppSpec {
        min_size: Some((theme::WINDOW_W, theme::WINDOW_H)),
        ..AppSpec::without_init("壹印", (theme::WINDOW_W, theme::WINDOW_H), ui::view)
    };
    let app = App::new(spec);
    let handle = app.handle();
    let init_handle = handle.clone();
    let app = app.init(move || app::State::new(init_handle, startup, shared));
    app.window_options(WindowOptions::default().borderless(true))
        .settle_ready(Duration::from_secs(60), |state| state.is_settled())
        .on_close(|state, _tx| state.shutdown())
        .on_quit(|state, _tx| state.shutdown())
        .run();
}
