use crate::core::models::{CandidateUpdate, SyncStatusSnapshot};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
    Error,
}

/// 后台 Worker 向 UI 根视图推送的统一事件
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub enum AppEvent {
    SyncStatusChanged(SyncStatusSnapshot),
    UpdatesFound(Vec<CandidateUpdate>),
    UpdateDownloadProgress { downloaded: u64, total: u64 },
    Toast { kind: ToastKind, message: String },
}
