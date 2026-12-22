use crate::bridge::sync_worker::AppServices;
use crate::core::events::{AppEvent, ToastKind};
use crate::core::models::{AppSettings, SyncStatusSnapshot, ThemePreference};
use crate::ui::AppPage;
use crate::ui::actions::{
    CheckUpdates, NavigateSettings, NavigateTasks, NavigateUpdater, NavigateWebDav, QuitApp,
    SyncNow, ToggleSidebar, ToggleTheme,
};
use crate::ui::shell::nav_sidebar::render_nav_sidebar;
use crate::ui::shell::status_bar::render_status_bar;
use crate::ui::shell::title_bar::render_title_bar;
use crate::ui::theme::apply_theme_preference;
use crate::ui::views::settings_view::SettingsView;
use crate::ui::views::tasks_view::TasksView;
use crate::ui::views::updater_view::UpdaterView;
use crate::ui::views::webdav_view::WebDavView;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _};
use gpui_kit::*;
use tokio::sync::mpsc;

pub struct AppShell {
    services: AppServices,
    settings: AppSettings,
    active_page: AppPage,
    sync_status: SyncStatusSnapshot,
    update_count: usize,
    tasks_view: Entity<TasksView>,
    webdav_view: Entity<WebDavView>,
    updater_view: Entity<UpdaterView>,
    settings_view: Entity<SettingsView>,
    _event_task: Task<()>,
}

impl AppShell {
    pub fn new(
        services: AppServices,
        mut event_rx: mpsc::Receiver<AppEvent>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let settings = services.config.load_settings().unwrap_or_default();
        let sync_status = services.current_sync_status();
        let tasks_view = cx.new(|cx| TasksView::new(services.clone(), window, cx));
        let webdav_view = cx.new(|cx| WebDavView::new(services.clone(), window, cx));
        let updater_view = cx.new(|cx| UpdaterView::new(services.clone(), window, cx));
        let settings_view = cx.new(|_| SettingsView::new(services.clone()));

        let this = cx.entity().downgrade();
        let event_task = cx.spawn_in(window, async move |_, cx| {
            while let Some(event) = event_rx.recv().await {
                let updated = this.update_in(cx, |shell, window, cx| {
                    shell.handle_event(event, window, cx);
                });
                if updated.is_err() {
                    break;
                }
            }
        });

        Self {
            services,
            settings,
            active_page: AppPage::Tasks,
            sync_status,
            update_count: 0,
            tasks_view,
            webdav_view,
            updater_view,
            settings_view,
            _event_task: event_task,
        }
    }

    fn handle_event(&mut self, event: AppEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            AppEvent::SyncStatusChanged(snapshot) => {
                self.sync_status = snapshot;
                cx.notify();
            }
            AppEvent::UpdatesFound(candidates) => {
                self.update_count = candidates.len();
                self.updater_view.update(cx, |view, cx| {
                    view.set_candidates(candidates, cx);
                });
                cx.notify();
            }
            AppEvent::UpdateDownloadProgress { .. } => {}
            AppEvent::Toast { kind, message } => {
                let note = match kind {
                    ToastKind::Info => Notification::info(message),
                    ToastKind::Success => Notification::success(message),
                    ToastKind::Warning => Notification::warning(message),
                    ToastKind::Error => Notification::error(message),
                };
                window.push_notification(note, cx);
            }
        }
    }

    fn navigate(&mut self, page: AppPage, cx: &mut Context<Self>) {
        if self.active_page != page {
            self.active_page = page;
            cx.notify();
        }
    }

    fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.settings.sidebar_collapsed = !self.settings.sidebar_collapsed;
        let _ = self.services.config.save_settings(&self.settings);
        cx.notify();
    }

    fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        let next = match self.settings.theme {
            ThemePreference::Dark => ThemePreference::Light,
            ThemePreference::Light => ThemePreference::Dark,
        };
        self.settings.theme = next;
        let _ = self.services.config.save_settings(&self.settings);
        apply_theme_preference(next, cx);
        self.settings_view.update(cx, |view, cx| {
            view.sync_theme_pref(next, cx);
        });
        cx.notify();
    }
}

impl Render for AppShell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pending_tasks = self.tasks_view.read(cx).pending_count();
        let active_page = self.active_page;
        let theme_pref = self.settings.theme;
        let collapsed = self.settings.sidebar_collapsed;
        let is_portable = self.services.paths.is_portable;

        let on_toggle_sidebar = cx.listener(|this, _, _, cx| this.toggle_sidebar(cx));
        let on_sync_now = cx.listener(|this, _, _, _| this.services.trigger_manual_sync());
        let on_toggle_theme = cx.listener(|this, _, _, cx| this.toggle_theme(cx));
        let on_open_settings = cx.listener(|this, _, _, cx| this.navigate(AppPage::Settings, cx));
        let on_open_webdav = cx.listener(|this, _, _, cx| this.navigate(AppPage::WebDav, cx));
        let on_open_updater = cx.listener(|this, _, _, cx| this.navigate(AppPage::Updater, cx));
        let this_for_nav = cx.entity().downgrade();

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .on_action(cx.listener(|this, _: &NavigateTasks, _, cx| {
                this.navigate(AppPage::Tasks, cx);
            }))
            .on_action(cx.listener(|this, _: &NavigateWebDav, _, cx| {
                this.navigate(AppPage::WebDav, cx);
            }))
            .on_action(cx.listener(|this, _: &NavigateUpdater, _, cx| {
                this.navigate(AppPage::Updater, cx);
            }))
            .on_action(cx.listener(|this, _: &NavigateSettings, _, cx| {
                this.navigate(AppPage::Settings, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleSidebar, _, cx| {
                this.toggle_sidebar(cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleTheme, _, cx| {
                this.toggle_theme(cx);
            }))
            .on_action(cx.listener(|this, _: &SyncNow, _, _| {
                this.services.trigger_manual_sync();
            }))
            .on_action(cx.listener(|this, _: &CheckUpdates, _, cx| {
                this.navigate(AppPage::Updater, cx);
            }))
            .on_action(|_: &QuitApp, _, cx| {
                cx.quit();
            })
            .child(render_title_bar(
                active_page,
                theme_pref,
                on_toggle_sidebar,
                on_sync_now,
                on_toggle_theme,
                on_open_settings,
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_stretch()
                    .flex_1()
                    .min_h_0()
                    .child(render_nav_sidebar(
                        active_page,
                        collapsed,
                        pending_tasks,
                        self.update_count > 0,
                        move |page, _, cx| {
                            let _ = this_for_nav.update(cx, |shell, cx| {
                                shell.navigate(page, cx);
                            });
                        },
                        cx,
                    ))
                    .child(div().flex_1().min_w_0().min_h_0().child(match active_page {
                        AppPage::Tasks => self.tasks_view.clone().into_any_element(),
                        AppPage::WebDav => self.webdav_view.clone().into_any_element(),
                        AppPage::Updater => self.updater_view.clone().into_any_element(),
                        AppPage::Settings => self.settings_view.clone().into_any_element(),
                    })),
            )
            .child(render_status_bar(
                &self.sync_status,
                self.update_count,
                is_portable,
                on_open_webdav,
                on_open_updater,
                cx,
            ))
    }
}
