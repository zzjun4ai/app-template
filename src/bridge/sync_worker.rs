use crate::bridge::tokio_bridge::spawn_tokio;
use crate::core::events::{AppEvent, ToastKind};
use crate::core::models::{SyncStateKind, SyncStatusSnapshot, WebDavConfig};
use crate::infra::paths::AppPaths;
use crate::infra::secrets::SecretStore;
use crate::infra::storage::ConfigStore;
use crate::infra::webdav::{SyncSummary, build_webdav_operator, sync_workspace};
use chrono::Utc;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::time::{Instant, sleep_until};

#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub enum SyncTrigger {
    LocalChanged,
    ManualSync,
    ConfigUpdated,
    Shutdown,
}

/// 跨视图共享的应用服务句柄（保持轻量 Clone）
#[derive(Clone)]
pub struct AppServices {
    pub paths: AppPaths,
    pub config: ConfigStore,
    pub sync_tx: mpsc::Sender<SyncTrigger>,
    pub sync_status: Arc<Mutex<SyncStatusSnapshot>>,
}

impl AppServices {
    pub fn new(paths: AppPaths, config: ConfigStore, event_tx: mpsc::Sender<AppEvent>) -> Self {
        let initial_cfg = config.load_webdav().unwrap_or_default();
        let initial_status = if initial_cfg.enabled {
            SyncStatusSnapshot {
                state: SyncStateKind::Idle,
                last_synced_at: None,
                last_message: "WebDAV 已就绪".to_string(),
            }
        } else {
            SyncStatusSnapshot::default()
        };

        let sync_status = Arc::new(Mutex::new(initial_status));
        let (sync_tx, sync_rx) = mpsc::channel(64);

        let worker_paths = paths.clone();
        let worker_config = config.clone();
        let worker_status = sync_status.clone();
        spawn_tokio(run_auto_upload_loop(
            sync_rx,
            worker_paths,
            worker_config,
            worker_status,
            event_tx,
        ));

        Self {
            paths,
            config,
            sync_tx,
            sync_status,
        }
    }

    pub fn notify_data_changed(&self) {
        let _ = self.sync_tx.try_send(SyncTrigger::LocalChanged);
    }

    pub fn trigger_manual_sync(&self) {
        let _ = self.sync_tx.try_send(SyncTrigger::ManualSync);
    }

    pub fn notify_config_updated(&self) {
        let _ = self.sync_tx.try_send(SyncTrigger::ConfigUpdated);
    }

    pub fn current_sync_status(&self) -> SyncStatusSnapshot {
        self.sync_status
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default()
    }
}

fn publish_status(
    shared: &Arc<Mutex<SyncStatusSnapshot>>,
    event_tx: &mpsc::Sender<AppEvent>,
    snapshot: SyncStatusSnapshot,
) {
    if let Ok(mut guard) = shared.lock() {
        *guard = snapshot.clone();
    }
    let _ = event_tx.try_send(AppEvent::SyncStatusChanged(snapshot));
}

async fn execute_sync(
    paths: &AppPaths,
    config_store: &ConfigStore,
    shared: &Arc<Mutex<SyncStatusSnapshot>>,
    event_tx: &mpsc::Sender<AppEvent>,
    is_manual: bool,
) {
    let cfg = config_store.load_webdav().unwrap_or_default();
    if !cfg.enabled || cfg.endpoint.trim().is_empty() {
        publish_status(shared, event_tx, SyncStatusSnapshot::default());
        if is_manual {
            let _ = event_tx.try_send(AppEvent::Toast {
                kind: ToastKind::Warning,
                message: "尚未启用或配置 WebDAV 服务器地址".to_string(),
            });
        }
        return;
    }

    let password = match SecretStore::get_webdav_password(&paths.app_id) {
        Ok(Some(pw)) => pw,
        Ok(None) => {
            let msg = "未在系统钥匙串中找到 WebDAV 密码".to_string();
            publish_status(
                shared,
                event_tx,
                SyncStatusSnapshot {
                    state: SyncStateKind::Error(msg.clone()),
                    last_synced_at: None,
                    last_message: msg.clone(),
                },
            );
            if is_manual {
                let _ = event_tx.try_send(AppEvent::Toast {
                    kind: ToastKind::Error,
                    message: msg,
                });
            }
            return;
        }
        Err(err) => {
            let msg = err.user_message();
            publish_status(
                shared,
                event_tx,
                SyncStatusSnapshot {
                    state: SyncStateKind::Error(msg.clone()),
                    last_synced_at: None,
                    last_message: msg,
                },
            );
            return;
        }
    };

    publish_status(
        shared,
        event_tx,
        SyncStatusSnapshot {
            state: SyncStateKind::Syncing,
            last_synced_at: None,
            last_message: "正在同步...".to_string(),
        },
    );

    let result = match build_webdav_operator(&cfg, &password, &paths.app_id) {
        Ok(op) => sync_workspace(paths, &cfg, &op).await,
        Err(err) => Err(err),
    };

    match result {
        Ok(summary) => {
            let snapshot = summary_to_snapshot(&summary);
            let toast_msg = snapshot.last_message.clone();
            let toast_kind = if summary.conflicts > 0 {
                ToastKind::Warning
            } else {
                ToastKind::Success
            };
            publish_status(shared, event_tx, snapshot);
            if is_manual || summary.conflicts > 0 {
                let _ = event_tx.try_send(AppEvent::Toast {
                    kind: toast_kind,
                    message: toast_msg,
                });
            }
        }
        Err(err) => {
            let msg = err.user_message();
            tracing::error!("WebDAV 同步失败: {err:?}");
            publish_status(
                shared,
                event_tx,
                SyncStatusSnapshot {
                    state: SyncStateKind::Error(msg.clone()),
                    last_synced_at: None,
                    last_message: msg.clone(),
                },
            );
            if is_manual {
                let _ = event_tx.try_send(AppEvent::Toast {
                    kind: ToastKind::Error,
                    message: msg,
                });
            }
        }
    }
}

fn summary_to_snapshot(summary: &SyncSummary) -> SyncStatusSnapshot {
    let now = Utc::now();
    if summary.conflicts > 0 {
        SyncStatusSnapshot {
            state: SyncStateKind::Conflict(summary.conflicts),
            last_synced_at: Some(now),
            last_message: format!(
                "上传 {} / 下载 {} / 冲突 {}（已保留副本）",
                summary.uploaded, summary.downloaded, summary.conflicts
            ),
        }
    } else {
        SyncStatusSnapshot {
            state: SyncStateKind::Synced,
            last_synced_at: Some(now),
            last_message: format!(
                "已同步（上传 {} / 下载 {}）",
                summary.uploaded, summary.downloaded
            ),
        }
    }
}

async fn run_auto_upload_loop(
    mut rx: mpsc::Receiver<SyncTrigger>,
    paths: AppPaths,
    config_store: ConfigStore,
    shared: Arc<Mutex<SyncStatusSnapshot>>,
    event_tx: mpsc::Sender<AppEvent>,
) {
    let mut cfg: WebDavConfig = config_store.load_webdav().unwrap_or_default();
    if cfg.enabled && cfg.sync_on_startup {
        execute_sync(&paths, &config_store, &shared, &event_tx, false).await;
    }

    let mut pending_deadline: Option<Instant> = None;
    let mut interval = make_interval(cfg.interval_mins);

    loop {
        tokio::select! {
            Some(trigger) = rx.recv() => {
                match trigger {
                    SyncTrigger::LocalChanged => {
                        if cfg.enabled && cfg.auto_upload {
                            let delay = Duration::from_secs(cfg.debounce_secs.max(1));
                            pending_deadline = Some(Instant::now() + delay);
                        }
                    }
                    SyncTrigger::ManualSync => {
                        pending_deadline = None;
                        execute_sync(&paths, &config_store, &shared, &event_tx, true).await;
                    }
                    SyncTrigger::ConfigUpdated => {
                        cfg = config_store.load_webdav().unwrap_or_default();
                        interval = make_interval(cfg.interval_mins);
                        if !cfg.enabled {
                            pending_deadline = None;
                            publish_status(&shared, &event_tx, SyncStatusSnapshot::default());
                        }
                    }
                    SyncTrigger::Shutdown => {
                        if cfg.enabled && (cfg.sync_on_exit || pending_deadline.is_some()) {
                            execute_sync(&paths, &config_store, &shared, &event_tx, false).await;
                        }
                        break;
                    }
                }
            }
            _ = async {
                if let Some(deadline) = pending_deadline {
                    sleep_until(deadline).await;
                } else {
                    std::future::pending::<()>().await;
                }
            } => {
                pending_deadline = None;
                execute_sync(&paths, &config_store, &shared, &event_tx, false).await;
            }
            _ = async {
                if let Some(ticker) = interval.as_mut() {
                    ticker.tick().await;
                } else {
                    std::future::pending::<()>().await;
                }
            } => {
                if cfg.enabled && cfg.auto_upload {
                    execute_sync(&paths, &config_store, &shared, &event_tx, false).await;
                }
            }
        }
    }
}

fn make_interval(interval_mins: u64) -> Option<tokio::time::Interval> {
    if interval_mins == 0 {
        return None;
    }
    let period = Duration::from_secs(interval_mins.saturating_mul(60));
    let mut ticker = tokio::time::interval_at(Instant::now() + period, period);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    Some(ticker)
}
