use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum TaskPriority {
    Low,
    #[default]
    Medium,
    High,
}

impl TaskPriority {
    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "低",
            Self::Medium => "中",
            Self::High => "高",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TaskItem {
    pub id: String,
    pub title: String,
    pub completed: bool,
    pub priority: TaskPriority,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreference {
    Light,
    #[default]
    Dark,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub schema_version: u32,
    pub theme: ThemePreference,
    pub font_size: f32,
    pub sidebar_collapsed: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            schema_version: 1,
            theme: ThemePreference::Dark,
            font_size: 14.0,
            sidebar_collapsed: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowState {
    pub width: f32,
    pub height: f32,
    pub maximized: bool,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            width: 1180.0,
            height: 760.0,
            maximized: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ConflictPolicy {
    #[default]
    KeepBoth,
    LocalWins,
    RemoteWins,
}

impl ConflictPolicy {
    pub fn label(self) -> &'static str {
        match self {
            Self::KeepBoth => "保留双方副本（推荐）",
            Self::LocalWins => "本地覆盖远端",
            Self::RemoteWins => "远端覆盖本地",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebDavConfig {
    pub schema_version: u32,
    pub enabled: bool,
    pub endpoint: String,
    pub username: String,
    pub remote_root: String,
    pub auto_upload: bool,
    pub debounce_secs: u64,
    pub interval_mins: u64,
    pub sync_on_startup: bool,
    pub sync_on_exit: bool,
    pub conflict_policy: ConflictPolicy,
}

impl Default for WebDavConfig {
    fn default() -> Self {
        Self {
            schema_version: 1,
            enabled: false,
            endpoint: String::new(),
            username: String::new(),
            remote_root: "/zzjun4ai".to_string(),
            auto_upload: true,
            debounce_secs: 3,
            interval_mins: 15,
            sync_on_startup: true,
            sync_on_exit: true,
            conflict_policy: ConflictPolicy::KeepBoth,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncStateKind {
    Disabled,
    Idle,
    Syncing,
    Synced,
    Conflict(usize),
    Error(String),
}

#[derive(Debug, Clone)]
pub struct SyncStatusSnapshot {
    pub state: SyncStateKind,
    #[allow(dead_code)]
    pub last_synced_at: Option<DateTime<Utc>>,
    pub last_message: String,
}

impl Default for SyncStatusSnapshot {
    fn default() -> Self {
        Self {
            state: SyncStateKind::Disabled,
            last_synced_at: None,
            last_message: "未启用 WebDAV 同步".to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum UpdateChannel {
    #[default]
    Stable,
    Beta,
}

impl UpdateChannel {
    pub fn label(self) -> &'static str {
        match self {
            Self::Stable => "正式版 (Stable)",
            Self::Beta => "测试版 (Beta)",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdaterConfig {
    pub schema_version: u32,
    pub auto_check: bool,
    pub channel: UpdateChannel,
    pub mirror_prefix: String,
    pub skipped_versions: Vec<String>,
    pub last_etag: Option<String>,
}

impl Default for UpdaterConfig {
    fn default() -> Self {
        Self {
            schema_version: 1,
            auto_check: true,
            channel: UpdateChannel::Stable,
            mirror_prefix: String::new(),
            skipped_versions: Vec::new(),
            last_etag: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseAssetSpec {
    pub url: String,
    pub size_bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseComponent {
    pub id: String,
    pub label: String,
    pub required: bool,
    pub default_checked: bool,
    pub version: String,
    pub install_subdir: Option<String>,
    pub targets: Option<BTreeMap<String, ReleaseAssetSpec>>,
    pub asset: Option<ReleaseAssetSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseManifest {
    pub schema_version: u32,
    pub app_id: String,
    pub version: String,
    pub channel: UpdateChannel,
    pub published_at: String,
    pub notes_markdown: String,
    pub components: Vec<ReleaseComponent>,
}

#[derive(Debug, Clone)]
pub struct SelectableUpdateItem {
    pub id: String,
    pub label: String,
    #[allow(dead_code)]
    pub version: String,
    pub required: bool,
    pub selected: bool,
    pub install_subdir: Option<String>,
    pub url: String,
    pub size_bytes: u64,
    pub sha256: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CandidateUpdate {
    pub tag_name: String,
    #[allow(dead_code)]
    pub version: String,
    pub prerelease: bool,
    #[allow(dead_code)]
    pub notes_markdown: String,
    pub items: Vec<SelectableUpdateItem>,
}
