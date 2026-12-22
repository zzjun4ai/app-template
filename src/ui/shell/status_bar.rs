use crate::core::meta;
use crate::core::models::{SyncStateKind, SyncStatusSnapshot};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub fn render_status_bar(
    sync: &SyncStatusSnapshot,
    update_count: usize,
    is_portable: bool,
    on_open_webdav: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_open_updater: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let (sync_icon, sync_color, sync_label) = match &sync.state {
        SyncStateKind::Disabled => (
            IconName::Globe,
            cx.theme().muted_foreground,
            "WebDAV 未启用".to_string(),
        ),
        SyncStateKind::Idle => (
            IconName::Globe,
            cx.theme().muted_foreground,
            "WebDAV 已就绪".to_string(),
        ),
        SyncStateKind::Syncing => (
            IconName::RefreshCw,
            cx.theme().primary,
            "正在同步...".to_string(),
        ),
        SyncStateKind::Synced => (
            IconName::Check,
            cx.theme().success_foreground,
            sync.last_message.clone(),
        ),
        SyncStateKind::Conflict(n) => (
            IconName::TriangleAlert,
            cx.theme().warning_foreground,
            format!("同步冲突 ({n})"),
        ),
        SyncStateKind::Error(_) => (
            IconName::CircleAlert,
            cx.theme().danger_foreground,
            "同步失败".to_string(),
        ),
    };

    let mode_label = if is_portable {
        "便携模式"
    } else {
        "标准目录"
    };

    div()
        .flex()
        .items_center()
        .justify_between()
        .flex_shrink_0()
        .h_6()
        .px_3()
        .text_xs()
        .bg(cx.theme().title_bar)
        .border_t_1()
        .border_color(cx.theme().border)
        .text_color(cx.theme().muted_foreground)
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .id("status-webdav-pill")
                        .flex()
                        .items_center()
                        .gap_1()
                        .text_color(sync_color)
                        .on_click(on_open_webdav)
                        .child(Icon::new(sync_icon).xsmall())
                        .child(sync_label),
                )
                .when(update_count > 0, |el| {
                    el.child(
                        div()
                            .id("status-update-pill")
                            .flex()
                            .items_center()
                            .gap_1()
                            .text_color(cx.theme().primary)
                            .on_click(on_open_updater)
                            .child(Icon::new(IconName::ArrowUp).xsmall())
                            .child(format!("发现 {update_count} 个新版本")),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(mode_label)
                .child(format!("v{}", meta::APP_VERSION)),
        )
}
