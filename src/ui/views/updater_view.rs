use crate::bridge::sync_worker::AppServices;
use crate::bridge::tokio_bridge::spawn_tokio;
use crate::core::meta;
use crate::core::models::{CandidateUpdate, UpdateChannel, UpdaterConfig};
use crate::infra::updater::{
    CheckUpdateOutcome, download_and_verify, fetch_candidate_updates, install_downloaded_item,
};
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::badge::Badge;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::form::{Field, Form};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::radio::RadioGroup;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, IconName, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub struct UpdaterView {
    services: AppServices,
    cfg: UpdaterConfig,
    mirror_input: Entity<InputState>,
    checking: bool,
    installing: bool,
    progress_pct: f32,
    status_message: SharedString,
    candidates: Vec<CandidateUpdate>,
    selected_candidate_ix: usize,
}

impl UpdaterView {
    pub fn new(services: AppServices, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let cfg = services.config.load_updater().unwrap_or_default();
        let mirror_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("可选：GitHub 加速代理前缀（留空直连）")
                .default_value(cfg.mirror_prefix.clone())
        });

        Self {
            services,
            cfg,
            mirror_input,
            checking: false,
            installing: false,
            progress_pct: 0.0,
            status_message: format!(
                "当前版本 v{}，点击“检查更新”获取最新版本",
                meta::APP_VERSION
            )
            .into(),
            candidates: Vec::new(),
            selected_candidate_ix: 0,
        }
    }

    pub fn set_candidates(&mut self, candidates: Vec<CandidateUpdate>, cx: &mut Context<Self>) {
        if !candidates.is_empty() {
            self.status_message = format!("发现 {} 个可用新版本", candidates.len()).into();
        }
        self.candidates = candidates;
        self.selected_candidate_ix = 0;
        cx.notify();
    }

    fn save_config(&mut self, cx: &App) -> UpdaterConfig {
        self.cfg.mirror_prefix = self.mirror_input.read(cx).value().trim().to_string();
        let _ = self.services.config.save_updater(&self.cfg);
        self.cfg.clone()
    }

    fn check_updates(&mut self, cx: &mut Context<Self>) {
        let cfg = self.save_config(cx);
        self.checking = true;
        self.status_message = "正在从 GitHub 检查更新…".into();
        cx.notify();

        let this = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            let result = spawn_tokio(async move {
                fetch_candidate_updates(
                    meta::GITHUB_OWNER,
                    meta::GITHUB_REPO,
                    meta::APP_VERSION,
                    &cfg,
                )
                .await
            })
            .await;

            let _ = this.update(cx, |view, cx| {
                view.checking = false;
                match result {
                    Ok(Ok(CheckUpdateOutcome::Available {
                        candidates,
                        new_etag,
                    })) => {
                        if let Some(etag) = new_etag {
                            view.cfg.last_etag = Some(etag);
                            let _ = view.services.config.save_updater(&view.cfg);
                        }
                        view.status_message =
                            format!("发现 {} 个可用更新", candidates.len()).into();
                        view.candidates = candidates;
                        view.selected_candidate_ix = 0;
                    }
                    Ok(Ok(CheckUpdateOutcome::UpToDate | CheckUpdateOutcome::NotModified)) => {
                        view.candidates.clear();
                        view.status_message =
                            format!("当前已是最新版本 v{}", meta::APP_VERSION).into();
                    }
                    Ok(Err(err)) => {
                        view.status_message = err.user_message().into();
                    }
                    Err(err) => {
                        view.status_message = format!("检查任务异常: {err}").into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn skip_selected_version(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(candidate) = self.candidates.get(self.selected_candidate_ix) else {
            return;
        };
        let tag = candidate.tag_name.clone();
        if !self.cfg.skipped_versions.contains(&tag) {
            self.cfg.skipped_versions.push(tag.clone());
            let _ = self.services.config.save_updater(&self.cfg);
        }
        self.candidates.remove(self.selected_candidate_ix);
        self.selected_candidate_ix = 0;
        self.status_message = format!("已跳过版本 {tag}").into();
        window.push_notification(format!("已跳过版本 {tag}"), cx);
        cx.notify();
    }

    fn apply_selected_update(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(candidate) = self.candidates.get(self.selected_candidate_ix) else {
            return;
        };
        let selected: Vec<_> = candidate
            .items
            .iter()
            .filter(|item| item.selected)
            .cloned()
            .collect();
        if selected.is_empty() {
            window.push_notification("请至少勾选一个需要更新的模块", cx);
            return;
        }

        let mirror = self.mirror_input.read(cx).value().trim().to_string();
        let paths = self.services.paths.clone();
        self.installing = true;
        self.progress_pct = 5.0;
        self.status_message = format!("正在下载并校验 {} 个模块…", selected.len()).into();
        cx.notify();

        let this = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            let result = spawn_tokio(async move {
                let staging = paths.updates_dir.join("staging");
                let mut needs_restart = false;
                for item in &selected {
                    let downloaded =
                        download_and_verify(item, &mirror, &staging, |_, _| {}).await?;
                    let replaced = install_downloaded_item(item, &downloaded, &paths)?;
                    needs_restart |= replaced;
                }
                Ok::<bool, crate::core::error::AppError>(needs_restart)
            })
            .await;

            let _ = this.update(cx, |view, cx| {
                view.installing = false;
                match result {
                    Ok(Ok(needs_restart)) => {
                        view.progress_pct = 100.0;
                        view.status_message = if needs_restart {
                            "更新安装完成，请重启应用以启用新版本".into()
                        } else {
                            "所选资源模块已更新完成".into()
                        };
                    }
                    Ok(Err(err)) => {
                        view.progress_pct = 0.0;
                        view.status_message = err.user_message().into();
                    }
                    Err(err) => {
                        view.progress_pct = 0.0;
                        view.status_message = format!("更新任务异常: {err}").into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for UpdaterView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let channel_ix = match self.cfg.channel {
            UpdateChannel::Stable => Some(0),
            UpdateChannel::Beta => Some(1),
        };
        let active_candidate = self.candidates.get(self.selected_candidate_ix).cloned();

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
                    .child(div().text_lg().font_semibold().child("GitHub 选择性更新"))
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!(
                                "仓库：{}/{} · {}",
                                meta::GITHUB_OWNER,
                                meta::GITHUB_REPO,
                                self.status_message
                            )),
                    ),
            )
            .child(
                Form::new()
                    .label_layout(Axis::Horizontal)
                    .child(
                        Field::new().label("启动自动检查").child(
                            Switch::new("updater-auto-check")
                                .checked(self.cfg.auto_check)
                                .on_change(cx.listener(|this, next, _, cx| {
                                    this.cfg.auto_check = *next;
                                    this.save_config(cx);
                                    cx.notify();
                                })),
                        ),
                    )
                    .child(
                        Field::new().label("更新频道").child(
                            RadioGroup::new("update-channel")
                                .children([
                                    UpdateChannel::Stable.label(),
                                    UpdateChannel::Beta.label(),
                                ])
                                .selected_index(channel_ix)
                                .on_change(cx.listener(|this, ix, _, cx| {
                                    this.cfg.channel = if *ix == 1 {
                                        UpdateChannel::Beta
                                    } else {
                                        UpdateChannel::Stable
                                    };
                                    this.save_config(cx);
                                    cx.notify();
                                })),
                        ),
                    )
                    .child(
                        Field::new()
                            .label("镜像加速前缀")
                            .child(Input::new(&self.mirror_input).cleanable(true)),
                    )
                    .footer(
                        Button::new("check-updates-btn")
                            .primary()
                            .loading(self.checking)
                            .icon(IconName::RefreshCw)
                            .label("检查更新")
                            .on_click(cx.listener(|this, _, _, cx| this.check_updates(cx))),
                    ),
            )
            .when(self.installing || self.progress_pct > 0.0, |el| {
                el.child(Progress::new("update-progress").value(self.progress_pct))
            })
            .when_some(active_candidate, |el, candidate| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .pt_4()
                        .border_t_1()
                        .border_color(cx.theme().border)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .font_semibold()
                                                .child(format!("可选更新 {}", candidate.tag_name)),
                                        )
                                        .when(candidate.prerelease, |b| {
                                            b.child(Badge::new().child("Beta"))
                                        }),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            Button::new("skip-version-btn")
                                                .ghost()
                                                .label("跳过此版本")
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.skip_selected_version(window, cx);
                                                })),
                                        )
                                        .child(
                                            Button::new("apply-update-btn")
                                                .primary()
                                                .loading(self.installing)
                                                .label("下载并更新所选")
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.apply_selected_update(window, cx);
                                                })),
                                        ),
                                ),
                        )
                        .children(candidate.items.into_iter().enumerate().map(|(ix, item)| {
                            let row_id = ElementId::Name(format!("update-item-{}", item.id).into());
                            let check_id =
                                ElementId::Name(format!("update-check-{}", item.id).into());
                            let mb = item.size_bytes as f64 / (1024.0 * 1024.0);
                            div()
                                .id(row_id)
                                .flex()
                                .items_center()
                                .justify_between()
                                .px_3()
                                .py_2()
                                .border_b_1()
                                .border_color(cx.theme().border)
                                .child(
                                    Checkbox::new(check_id)
                                        .checked(item.selected)
                                        .disabled(item.required)
                                        .label(item.label.clone())
                                        .on_change(cx.listener(move |this, next, _, cx| {
                                            if let Some(cand) =
                                                this.candidates.get_mut(this.selected_candidate_ix)
                                                && let Some(target) = cand.items.get_mut(ix)
                                            {
                                                target.selected = *next;
                                                cx.notify();
                                            }
                                        })),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!("{mb:.2} MB")),
                                )
                        })),
                )
            })
    }
}
