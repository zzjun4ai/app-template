use crate::core::meta;
use crate::core::models::ThemePreference;
use crate::ui::AppPage;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, TitleBar};
use gpui_kit::*;

pub fn render_title_bar(
    active_page: AppPage,
    theme_pref: ThemePreference,
    on_toggle_sidebar: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_sync_now: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_toggle_theme: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_open_settings: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let theme_icon = match theme_pref {
        ThemePreference::Dark => IconName::Sun,
        ThemePreference::Light => IconName::Moon,
    };
    let theme_tip = match theme_pref {
        ThemePreference::Dark => "切换到浅色主题",
        ThemePreference::Light => "切换到深色主题",
    };

    TitleBar::new()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    Button::new("toggle-sidebar")
                        .ghost()
                        .small()
                        .icon(IconName::PanelLeft)
                        .tooltip("折叠/展开侧栏 (Ctrl+B)")
                        .on_click(on_toggle_sidebar),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_sm()
                        .child(
                            Icon::new(IconName::LayoutDashboard)
                                .small()
                                .text_color(cx.theme().primary),
                        )
                        .child(div().font_semibold().child(meta::APP_NAME))
                        .child(div().text_color(cx.theme().muted_foreground).child("/"))
                        .child(
                            div()
                                .text_color(cx.theme().muted_foreground)
                                .child(active_page.label()),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap_1()
                .pr_2()
                .child(
                    Button::new("title-sync-btn")
                        .ghost()
                        .small()
                        .icon(IconName::RefreshCw)
                        .tooltip("立即执行 WebDAV 同步 (Ctrl+S)")
                        .on_click(on_sync_now),
                )
                .child(
                    Button::new("title-theme-btn")
                        .ghost()
                        .small()
                        .icon(theme_icon)
                        .tooltip(theme_tip)
                        .on_click(on_toggle_theme),
                )
                .child(
                    Button::new("title-settings-btn")
                        .ghost()
                        .small()
                        .icon(IconName::Settings)
                        .tooltip("外观与存储设置 (Ctrl+,)")
                        .on_click(on_open_settings),
                ),
        )
}
