use crate::bridge::sync_worker::AppServices;
use crate::core::models::{AppSettings, ThemePreference};
use crate::infra::paths::dir_size_bytes;
use crate::ui::theme::{apply_font_size, apply_theme_preference};
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::form::{Field, Form};
use gpui_kit::component::radio::RadioGroup;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _};
use gpui_kit::*;

pub struct SettingsView {
    services: AppServices,
    settings: AppSettings,
    cache_bytes: u64,
}

impl SettingsView {
    pub fn new(services: AppServices) -> Self {
        let settings = services.config.load_settings().unwrap_or_default();
        let cache_bytes = dir_size_bytes(&services.paths.cache_dir);
        Self {
            services,
            settings,
            cache_bytes,
        }
    }

    pub fn sync_theme_pref(&mut self, pref: ThemePreference, cx: &mut Context<Self>) {
        self.settings.theme = pref;
        cx.notify();
    }

    fn save(&self) {
        let _ = self.services.config.save_settings(&self.settings);
        self.services.notify_data_changed();
    }

    fn clear_cache(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cache_dir = &self.services.paths.cache_dir;
        if let Ok(entries) = std::fs::read_dir(cache_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    let _ = std::fs::remove_dir_all(path);
                } else {
                    let _ = std::fs::remove_file(path);
                }
            }
        }
        self.cache_bytes = dir_size_bytes(cache_dir);
        window.push_notification("本地缓存已清空", cx);
        cx.notify();
    }
}

impl Render for SettingsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme_ix = match self.settings.theme {
            ThemePreference::Dark => Some(0),
            ThemePreference::Light => Some(1),
        };
        let zoom_ix = if (self.settings.font_size - 13.0).abs() < 0.5 {
            Some(0)
        } else if (self.settings.font_size - 16.0).abs() < 0.5 {
            Some(2)
        } else {
            Some(1)
        };
        let cache_mb = self.cache_bytes as f64 / (1024.0 * 1024.0);
        let paths = &self.services.paths;

        div()
            .flex()
            .flex_col()
            .size_full()
            .overflow_y_scrollbar()
            .p_6()
            .gap_4()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_lg().font_semibold().child("外观与存储规范"))
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!(
                                "标准化数据标识：{}（{}）",
                                paths.app_id,
                                if paths.is_portable {
                                    "便携模式"
                                } else {
                                    "系统标准目录"
                                }
                            )),
                    ),
            )
            .child(
                Form::new()
                    .label_layout(Axis::Horizontal)
                    .child(
                        Field::new().label("界面主题").child(
                            RadioGroup::new("theme-pref")
                                .children([
                                    "深色 (zzjun4ai Flat Dark)",
                                    "浅色 (zzjun4ai Flat Light)",
                                ])
                                .selected_index(theme_ix)
                                .on_change(cx.listener(|this, ix, _, cx| {
                                    this.settings.theme = if *ix == 1 {
                                        ThemePreference::Light
                                    } else {
                                        ThemePreference::Dark
                                    };
                                    apply_theme_preference(this.settings.theme, cx);
                                    this.save();
                                    cx.notify();
                                })),
                        ),
                    )
                    .child(
                        Field::new().label("界面缩放").child(
                            RadioGroup::new("font-zoom")
                                .children(["紧凑 (13px)", "标准 (14px)", "舒适 (16px)"])
                                .selected_index(zoom_ix)
                                .on_change(cx.listener(|this, ix, _, cx| {
                                    this.settings.font_size = match ix {
                                        0 => 13.0,
                                        2 => 16.0,
                                        _ => 14.0,
                                    };
                                    apply_font_size(this.settings.font_size, cx);
                                    this.save();
                                    cx.notify();
                                })),
                        ),
                    )
                    .child(
                        Field::new().label("本地缓存").child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .child(div().text_sm().child(format!("{cache_mb:.2} MB")))
                                .child(
                                    Button::new("clear-cache-btn")
                                        .outline()
                                        .label("清空缓存")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.clear_cache(window, cx);
                                        })),
                                ),
                        ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .pt_4()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(div().text_sm().font_medium().child("标准目录位置"))
                    .child(path_row(
                        "配置目录",
                        paths.config_dir.display().to_string(),
                        cx,
                    ))
                    .child(path_row(
                        "数据目录",
                        paths.data_dir.display().to_string(),
                        cx,
                    ))
                    .child(path_row(
                        "主题目录",
                        paths.themes_dir.display().to_string(),
                        cx,
                    ))
                    .child(path_row(
                        "缓存目录",
                        paths.cache_dir.display().to_string(),
                        cx,
                    ))
                    .child(path_row(
                        "日志目录",
                        paths.logs_dir.display().to_string(),
                        cx,
                    ))
                    .child(path_row(
                        "更新目录",
                        paths.updates_dir.display().to_string(),
                        cx,
                    )),
            )
    }
}

fn path_row(label: &'static str, value: String, cx: &App) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_3()
        .text_xs()
        .child(
            div()
                .w_20()
                .text_color(cx.theme().muted_foreground)
                .child(label),
        )
        .child(div().flex_1().min_w_0().child(value))
}
