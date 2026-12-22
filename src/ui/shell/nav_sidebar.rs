use crate::ui::AppPage;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::badge::Badge;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub fn render_nav_sidebar(
    active_page: AppPage,
    collapsed: bool,
    pending_tasks: usize,
    has_updates: bool,
    on_navigate: impl Fn(AppPage, &mut Window, &mut App) + Clone + 'static,
    cx: &App,
) -> impl IntoElement {
    let items: &[(AppPage, IconName, Option<usize>, bool)] = &[
        (AppPage::Tasks, IconName::Check, Some(pending_tasks), false),
        (AppPage::WebDav, IconName::Globe, None, false),
        (AppPage::Updater, IconName::ArrowUp, None, has_updates),
        (AppPage::Settings, IconName::Settings, None, false),
    ];

    let mut container = div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .h_full()
        .bg(cx.theme().sidebar)
        .border_r_1()
        .border_color(cx.theme().sidebar_border)
        .p_2()
        .gap_1();

    container = if collapsed {
        container.w_12()
    } else {
        container.w_56()
    };

    for &(page, ref icon, count, dot) in items {
        let is_active = page == active_page;
        let handler = on_navigate.clone();
        let row_bg = if is_active {
            cx.theme().list_active
        } else {
            cx.theme().sidebar
        };
        let fg = if is_active {
            cx.theme().accent_foreground
        } else {
            cx.theme().sidebar_foreground
        };

        let mut row = div()
            .id(("nav-item", page as usize))
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .h_8()
            .rounded(cx.theme().radius)
            .bg(row_bg)
            .text_color(fg)
            .text_sm()
            .when(!is_active, |el| el.hover(|s| s.bg(cx.theme().list_hover)))
            .when(is_active, |el| el.font_medium())
            .on_click(move |_, window, cx| handler(page, window, cx))
            .child(Icon::new(icon.clone()).small().text_color(fg));

        if !collapsed {
            row = row.child(div().flex_1().min_w_0().child(page.label()));
            if let Some(n) = count
                && n > 0
            {
                row = row.child(Badge::new().count(n));
            } else if dot {
                row = row.child(div().size_2().rounded_full().bg(cx.theme().primary));
            }
        }

        container = container.child(row);
    }

    container
}
