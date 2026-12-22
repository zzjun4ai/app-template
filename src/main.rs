#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod bridge;
mod core;
mod infra;
mod ui;

use crate::app::AppShell;
use crate::bridge::sync_worker::AppServices;
use crate::bridge::tokio_bridge::init_tokio_bridge;
use crate::core::meta;
use crate::infra::paths::AppPaths;
use crate::infra::single_instance::SingleInstanceGuard;
use crate::infra::storage::ConfigStore;
use crate::infra::telemetry::init_telemetry;
use crate::ui::actions::register_keybindings;
use crate::ui::theme::init_theme;
use gpui_kit::*;
use tokio::sync::mpsc;

#[cfg(feature = "mimalloc")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    let paths = match AppPaths::resolve(meta::APP_SLUG) {
        Ok(paths) => paths,
        Err(err) => {
            eprintln!("启动失败：{err}");
            return;
        }
    };

    let _instance_guard = match SingleInstanceGuard::acquire(&paths.lock_file()) {
        Ok(guard) => guard,
        Err(err) => {
            eprintln!("{err}");
            return;
        }
    };

    init_telemetry(&paths.logs_dir);
    let _tokio_handle = init_tokio_bridge();
    tracing::info!("启动 {} ({})", meta::APP_NAME, paths.app_id);

    let config = ConfigStore::new(paths.clone());
    let settings = config.load_settings().unwrap_or_default();
    let window_state = config.load_window_state();

    let (event_tx, event_rx) = mpsc::channel(64);
    let services = AppServices::new(paths.clone(), config, event_tx);

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            register_keybindings(cx);
            init_theme(&paths.themes_dir, &settings, cx);

            let bounds = Bounds::centered(
                None,
                size(
                    px(window_state.width.max(760.0)),
                    px(window_state.height.max(520.0)),
                ),
                cx,
            );
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(760.0), px(520.0))),
                titlebar: Some(TitlebarOptions {
                    title: Some(meta::APP_NAME.into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                ..Default::default()
            };

            let app_services = services.clone();
            gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| AppShell::new(app_services, event_rx, window, cx))
            })
            .detach_and_log_err(cx);
        });
}
