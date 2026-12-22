use crate::bridge::sync_worker::AppServices;
use crate::bridge::tokio_bridge::spawn_tokio;
use crate::core::models::{ConflictPolicy, WebDavConfig};
use crate::infra::secrets::SecretStore;
use crate::infra::webdav::{build_webdav_operator, test_connection};
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::form::{Field, Form};
use gpui_kit::component::input::{Input, InputContentType, InputState};
use gpui_kit::component::radio::RadioGroup;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, IconName, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub struct WebDavView {
    services: AppServices,
    cfg: WebDavConfig,
    endpoint_input: Entity<InputState>,
    username_input: Entity<InputState>,
    password_input: Entity<InputState>,
    root_input: Entity<InputState>,
    debounce_input: Entity<InputState>,
    interval_input: Entity<InputState>,
    testing: bool,
    test_result: Option<SharedString>,
}

impl WebDavView {
    pub fn new(services: AppServices, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let cfg = services.config.load_webdav().unwrap_or_default();
        let saved_pw = SecretStore::get_webdav_password(&services.paths.app_id)
            .ok()
            .flatten()
            .unwrap_or_default();

        let endpoint_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("https://dav.jianguoyun.com/dav/")
                .default_value(cfg.endpoint.clone())
        });
        let username_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("WebDAV 用户名")
                .default_value(cfg.username.clone())
        });
        let password_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("密码（仅保存至系统钥匙串）")
                .default_value(saved_pw)
        });
        let root_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("/zzjun4ai")
                .default_value(cfg.remote_root.clone())
        });
        let debounce_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("3")
                .default_value(cfg.debounce_secs.to_string())
        });
        let interval_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("15")
                .default_value(cfg.interval_mins.to_string())
        });

        Self {
            services,
            cfg,
            endpoint_input,
            username_input,
            password_input,
            root_input,
            debounce_input,
            interval_input,
            testing: false,
            test_result: None,
        }
    }

    fn collect_config(&mut self, cx: &App) -> (WebDavConfig, String) {
        self.cfg.endpoint = self.endpoint_input.read(cx).value().trim().to_string();
        self.cfg.username = self.username_input.read(cx).value().trim().to_string();
        self.cfg.remote_root = {
            let v = self.root_input.read(cx).value().trim().to_string();
            if v.is_empty() {
                "/zzjun4ai".to_string()
            } else {
                v
            }
        };
        self.cfg.debounce_secs = self
            .debounce_input
            .read(cx)
            .value()
            .trim()
            .parse()
            .unwrap_or(3);
        self.cfg.interval_mins = self
            .interval_input
            .read(cx)
            .value()
            .trim()
            .parse()
            .unwrap_or(15);
        let password = self.password_input.read(cx).value().to_string();
        (self.cfg.clone(), password)
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (cfg, password) = self.collect_config(cx);
        if let Err(err) = self.services.config.save_webdav(&cfg) {
            window.push_notification(err.user_message(), cx);
            return;
        }
        if !password.is_empty() {
            if let Err(err) =
                SecretStore::set_webdav_password(&self.services.paths.app_id, &password)
            {
                window.push_notification(err.user_message(), cx);
                return;
            }
        } else {
            let _ = SecretStore::delete_webdav_password(&self.services.paths.app_id);
        }
        self.services.notify_config_updated();
        window.push_notification("WebDAV 设置已保存（密码已托管至系统钥匙串）", cx);
        cx.notify();
    }

    fn run_test(&mut self, cx: &mut Context<Self>) {
        let (cfg, password) = self.collect_config(cx);
        let app_id = self.services.paths.app_id.clone();
        self.testing = true;
        self.test_result = Some("正在测试连接…".into());
        cx.notify();

        let this = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            let result = spawn_tokio(async move {
                let op = build_webdav_operator(&cfg, &password, &app_id)?;
                test_connection(&op).await
            })
            .await;

            let _ = this.update(cx, |view, cx| {
                view.testing = false;
                view.test_result = Some(match result {
                    Ok(Ok(())) => "连接成功，远端目录可读写".into(),
                    Ok(Err(err)) => err.user_message().into(),
                    Err(err) => format!("测试任务异常: {err}").into(),
                });
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for WebDavView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let conflict_ix = match self.cfg.conflict_policy {
            ConflictPolicy::KeepBoth => Some(0),
            ConflictPolicy::LocalWins => Some(1),
            ConflictPolicy::RemoteWins => Some(2),
        };
        let status = self.services.current_sync_status();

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
                    .child(div().text_lg().font_semibold().child("WebDAV 自动同步"))
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!(
                                "远端路径：/zzjun4ai/{}/（当前状态：{}）",
                                self.services.paths.app_id, status.last_message
                            )),
                    ),
            )
            .child(
                Form::new()
                    .label_layout(Axis::Horizontal)
                    .child(
                        Field::new().label("启用同步").child(
                            Switch::new("webdav-enabled")
                                .checked(self.cfg.enabled)
                                .on_change(cx.listener(|this, next, _, cx| {
                                    this.cfg.enabled = *next;
                                    cx.notify();
                                })),
                        ),
                    )
                    .child(
                        Field::new()
                            .label("服务器地址")
                            .child(Input::new(&self.endpoint_input).cleanable(true)),
                    )
                    .child(
                        Field::new()
                            .label("用户名")
                            .child(Input::new(&self.username_input).cleanable(true)),
                    )
                    .child(
                        Field::new().label("密码").child(
                            Input::new(&self.password_input)
                                .content_type(InputContentType::Password)
                                .mask_toggle(),
                        ),
                    )
                    .child(
                        Field::new()
                            .label("远端根目录")
                            .child(Input::new(&self.root_input)),
                    )
                    .child(
                        Field::new().label("自动上传").child(
                            Switch::new("webdav-auto-upload")
                                .checked(self.cfg.auto_upload)
                                .on_change(cx.listener(|this, next, _, cx| {
                                    this.cfg.auto_upload = *next;
                                    cx.notify();
                                })),
                        ),
                    )
                    .child(
                        Field::new()
                            .label("防抖延迟(秒)")
                            .child(Input::new(&self.debounce_input)),
                    )
                    .child(
                        Field::new()
                            .label("定时间隔(分)")
                            .child(Input::new(&self.interval_input)),
                    )
                    .child(
                        Field::new().label("冲突策略").child(
                            RadioGroup::new("conflict-policy")
                                .children([
                                    ConflictPolicy::KeepBoth.label(),
                                    ConflictPolicy::LocalWins.label(),
                                    ConflictPolicy::RemoteWins.label(),
                                ])
                                .selected_index(conflict_ix)
                                .on_change(cx.listener(|this, ix, _, cx| {
                                    this.cfg.conflict_policy = match ix {
                                        1 => ConflictPolicy::LocalWins,
                                        2 => ConflictPolicy::RemoteWins,
                                        _ => ConflictPolicy::KeepBoth,
                                    };
                                    cx.notify();
                                })),
                        ),
                    )
                    .footer(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("webdav-test-btn")
                                    .outline()
                                    .loading(self.testing)
                                    .label("测试连接")
                                    .on_click(cx.listener(|this, _, _, cx| this.run_test(cx))),
                            )
                            .child(
                                Button::new("webdav-sync-now-btn")
                                    .outline()
                                    .icon(IconName::RefreshCw)
                                    .label("立即同步")
                                    .on_click(cx.listener(|this, _, _, _| {
                                        this.services.trigger_manual_sync();
                                    })),
                            )
                            .child(
                                Button::new("webdav-save-btn")
                                    .primary()
                                    .label("保存配置")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.save(window, cx);
                                    })),
                            ),
                    ),
            )
            .when_some(self.test_result.clone(), |el, msg| {
                el.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(msg),
                )
            })
    }
}
