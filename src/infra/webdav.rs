use crate::core::error::AppError;
use crate::core::models::{ConflictPolicy, WebDavConfig};
use crate::infra::paths::{AppPaths, write_atomic};
use crate::infra::storage::create_sqlite_snapshot;
use chrono::Utc;
use opendal::Operator;
use opendal::layers::{ConcurrentLimitLayer, RetryLayer, TimeoutLayer};
use opendal::services::Webdav;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SyncManifest {
    pub files: BTreeMap<String, String>, // rel_path -> sha256
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncAction {
    NoOp,
    UploadLocal,
    DownloadRemote,
    Conflict,
}

#[derive(Debug, Clone, Default)]
pub struct SyncSummary {
    pub uploaded: usize,
    pub downloaded: usize,
    pub conflicts: usize,
}

pub fn build_webdav_operator(
    cfg: &WebDavConfig,
    password: &str,
    app_id: &str,
) -> Result<Operator, AppError> {
    let endpoint = cfg.endpoint.trim();
    if endpoint.is_empty() {
        return Err(AppError::WebDav("服务器地址不能为空".to_string()));
    }
    let root = format!("{}/{}/", cfg.remote_root.trim_end_matches('/'), app_id);
    let builder = Webdav::default()
        .endpoint(endpoint)
        .username(&cfg.username)
        .password(password)
        .root(&root);

    let op = Operator::new(builder)
        .map_err(|e| AppError::WebDav(e.to_string()))?
        .layer(
            RetryLayer::new()
                .with_max_times(3)
                .with_min_delay(Duration::from_millis(500))
                .with_max_delay(Duration::from_secs(6)),
        )
        .layer(
            TimeoutLayer::new()
                .with_timeout(Duration::from_secs(30))
                .with_io_timeout(Duration::from_secs(60)),
        )
        .layer(ConcurrentLimitLayer::new(4))
        .finish();
    Ok(op)
}

pub async fn test_connection(op: &Operator) -> Result<(), AppError> {
    op.create_dir("meta/")
        .await
        .map_err(|e| AppError::WebDav(format!("创建远端目录失败: {e}")))?;
    op.write("meta/.probe", "ok")
        .await
        .map_err(|e| AppError::WebDav(format!("写入探测文件失败: {e}")))?;
    let _ = op.delete("meta/.probe").await;
    Ok(())
}

pub fn compute_sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

/// 三方基线比对（本地 SHA-256、上次同步基线 SHA-256、远端 SHA-256）
pub fn classify_sync_action(
    base_hash: Option<&str>,
    local_hash: Option<&str>,
    remote_hash: Option<&str>,
) -> SyncAction {
    match (base_hash, local_hash, remote_hash) {
        (_, Some(l), Some(r)) if l == r => SyncAction::NoOp,
        (None, Some(_), None) => SyncAction::UploadLocal,
        (None, None, Some(_)) => SyncAction::DownloadRemote,
        (None, Some(_), Some(_)) => SyncAction::Conflict,
        (Some(b), Some(l), Some(r)) if l != b && r == b => SyncAction::UploadLocal,
        (Some(b), Some(l), Some(r)) if l == b && r != b => SyncAction::DownloadRemote,
        (Some(_), Some(_), Some(_)) => SyncAction::Conflict,
        (Some(_), Some(_), None) => SyncAction::UploadLocal,
        (Some(_), None, Some(_)) => SyncAction::DownloadRemote,
        (_, None, None) => SyncAction::NoOp,
    }
}

pub async fn upload_atomic(
    op: &Operator,
    remote_rel_path: &str,
    device_id: &str,
    bytes: Vec<u8>,
) -> Result<String, AppError> {
    let hash = compute_sha256_hex(&bytes);
    let tmp_path = format!("{remote_rel_path}.uploading.{device_id}.tmp");
    if let Some((parent, _)) = remote_rel_path.rsplit_once('/') {
        let _ = op.create_dir(&format!("{parent}/")).await;
    }
    op.write(&tmp_path, bytes)
        .await
        .map_err(|e| AppError::WebDav(format!("上传临时文件失败: {e}")))?;
    if op.rename(&tmp_path, remote_rel_path).await.is_err() {
        op.copy(&tmp_path, remote_rel_path)
            .await
            .map_err(|e| AppError::WebDav(format!("提交远端文件失败: {e}")))?;
        let _ = op.delete(&tmp_path).await;
    }
    Ok(hash)
}

/// 同步配置目录与 SQLite 安全快照，严格排除 cache/logs/updates/state
pub async fn sync_workspace(
    paths: &AppPaths,
    cfg: &WebDavConfig,
    op: &Operator,
) -> Result<SyncSummary, AppError> {
    let device_id = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "device".to_string());
    let mut manifest = load_manifest(&paths.sync_manifest_file());
    let mut summary = SyncSummary::default();

    let mut sync_targets: Vec<(String, PathBuf)> = vec![
        ("config/settings.toml".into(), paths.settings_file()),
        ("config/webdav.toml".into(), paths.webdav_file()),
        ("config/updater.toml".into(), paths.updater_file()),
    ];

    let snap_path = paths.sync_dir.join("app.db.snapshot");
    if paths.db_file().exists() {
        create_sqlite_snapshot(&paths.db_file(), &snap_path)?;
        sync_targets.push(("data/app.db".into(), snap_path.clone()));
    }

    for (rel_path, local_path) in sync_targets {
        let local_bytes = fs::read(&local_path).ok();
        let local_hash = local_bytes.as_deref().map(compute_sha256_hex);
        let remote_bytes = op.read(&rel_path).await.ok().map(|b| b.to_vec());
        let remote_hash = remote_bytes.as_deref().map(compute_sha256_hex);
        let base_hash = manifest.files.get(&rel_path).map(String::as_str);

        match classify_sync_action(base_hash, local_hash.as_deref(), remote_hash.as_deref()) {
            SyncAction::NoOp => {}
            SyncAction::UploadLocal => {
                if let Some(bytes) = local_bytes {
                    let hash = upload_atomic(op, &rel_path, &device_id, bytes).await?;
                    manifest.files.insert(rel_path, hash);
                    summary.uploaded += 1;
                }
            }
            SyncAction::DownloadRemote => {
                if let Some(bytes) = remote_bytes {
                    let hash = compute_sha256_hex(&bytes);
                    let target = if rel_path == "data/app.db" {
                        paths.db_file()
                    } else {
                        local_path
                    };
                    write_atomic(&target, &bytes)?;
                    manifest.files.insert(rel_path, hash);
                    summary.downloaded += 1;
                }
            }
            SyncAction::Conflict => {
                handle_conflict(
                    paths,
                    cfg.conflict_policy,
                    op,
                    &device_id,
                    &rel_path,
                    &local_path,
                    local_bytes,
                    remote_bytes,
                    &mut manifest,
                    &mut summary,
                )
                .await?;
            }
        }
    }

    let _ = fs::remove_file(&snap_path);
    save_manifest(&paths.sync_manifest_file(), &manifest)?;
    Ok(summary)
}

#[allow(clippy::too_many_arguments)]
async fn handle_conflict(
    paths: &AppPaths,
    policy: ConflictPolicy,
    op: &Operator,
    device_id: &str,
    rel_path: &str,
    local_path: &Path,
    local_bytes: Option<Vec<u8>>,
    remote_bytes: Option<Vec<u8>>,
    manifest: &mut SyncManifest,
    summary: &mut SyncSummary,
) -> Result<(), AppError> {
    let ts = Utc::now().format("%Y%m%d-%H%M%S");
    match policy {
        ConflictPolicy::KeepBoth => {
            if let Some(bytes) = remote_bytes {
                let name = rel_path.replace('/', "_");
                let backup = paths
                    .conflicts_dir
                    .join(format!("{name}.conflict-{device_id}-{ts}"));
                write_atomic(&backup, &bytes)?;
            }
            summary.conflicts += 1;
        }
        ConflictPolicy::LocalWins => {
            if let Some(bytes) = local_bytes {
                let hash = upload_atomic(op, rel_path, device_id, bytes).await?;
                manifest.files.insert(rel_path.to_string(), hash);
                summary.uploaded += 1;
            }
        }
        ConflictPolicy::RemoteWins => {
            if let Some(local) = local_bytes {
                let name = rel_path.replace('/', "_");
                let backup = paths.conflicts_dir.join(format!("{name}.local-bak-{ts}"));
                write_atomic(&backup, &local)?;
            }
            if let Some(remote) = remote_bytes {
                let hash = compute_sha256_hex(&remote);
                let target = if rel_path == "data/app.db" {
                    paths.db_file()
                } else {
                    local_path.to_path_buf()
                };
                write_atomic(&target, &remote)?;
                manifest.files.insert(rel_path.to_string(), hash);
                summary.downloaded += 1;
            }
        }
    }
    Ok(())
}

fn load_manifest(path: &Path) -> SyncManifest {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_manifest(path: &Path, manifest: &SyncManifest) -> Result<(), AppError> {
    let json = serde_json::to_vec_pretty(manifest)
        .map_err(|e| AppError::WebDav(format!("序列化同步基线失败: {e}")))?;
    write_atomic(path, &json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_way_diff_classifies_properly() {
        assert_eq!(
            classify_sync_action(Some("a"), Some("a"), Some("a")),
            SyncAction::NoOp
        );
        assert_eq!(
            classify_sync_action(Some("a"), Some("b"), Some("a")),
            SyncAction::UploadLocal
        );
        assert_eq!(
            classify_sync_action(Some("a"), Some("a"), Some("c")),
            SyncAction::DownloadRemote
        );
        assert_eq!(
            classify_sync_action(Some("a"), Some("b"), Some("c")),
            SyncAction::Conflict
        );
        assert_eq!(
            classify_sync_action(None, Some("x"), None),
            SyncAction::UploadLocal
        );
        assert_eq!(
            classify_sync_action(None, None, Some("y")),
            SyncAction::DownloadRemote
        );
        assert_eq!(
            classify_sync_action(None, Some("x"), Some("y")),
            SyncAction::Conflict
        );
    }
}
