use crate::core::models::{AppSettings, ThemePreference};
use crate::infra::paths::write_atomic;
use gpui_kit::component::{Theme, ThemeMode, ThemeRegistry};
use gpui_kit::{App, SharedString, px};
use std::path::Path;

const DEFAULT_THEME_JSON: &str = include_str!("../../assets/themes/zzjun4ai-theme.json");
const LIGHT_THEME_NAME: &str = "zzjun4ai Flat Light";
const DARK_THEME_NAME: &str = "zzjun4ai Flat Dark";

/// 首次启动时将内置主题 JSON 写入 zzjun4ai.<app>.desktop/themes/ 并开启热重载监听
pub fn init_theme(themes_dir: &Path, settings: &AppSettings, cx: &mut App) {
    let target = themes_dir.join("zzjun4ai-theme.json");
    if !target.exists() {
        let _ = write_atomic(&target, DEFAULT_THEME_JSON.as_bytes());
    }

    let initial_mode = settings.theme;
    let initial_font_size = settings.font_size.clamp(12.0, 20.0);

    let _ = ThemeRegistry::watch_dir(themes_dir.to_path_buf(), cx, move |cx| {
        apply_theme_preference(initial_mode, cx);
    });

    apply_theme_preference(initial_mode, cx);
    apply_font_size(initial_font_size, cx);
}

pub fn apply_theme_preference(pref: ThemePreference, cx: &mut App) {
    let (target_name, mode) = match pref {
        ThemePreference::Light => (SharedString::from(LIGHT_THEME_NAME), ThemeMode::Light),
        ThemePreference::Dark => (SharedString::from(DARK_THEME_NAME), ThemeMode::Dark),
    };

    let config = ThemeRegistry::global(cx)
        .themes()
        .get(&target_name)
        .cloned();

    if let Some(cfg) = config {
        Theme::update(cx, |theme| {
            theme.apply_config(&cfg);
        });
    } else {
        Theme::change(mode, None, cx);
    }
}

pub fn apply_font_size(size: f32, cx: &mut App) {
    let clamped = size.clamp(12.0, 20.0);
    Theme::update(cx, |theme| {
        theme.font_size = px(clamped);
    });
}
