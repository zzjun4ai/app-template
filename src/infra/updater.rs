use crate::core::error::AppError;
use crate::core::models::{
    CandidateUpdate, ReleaseManifest, SelectableUpdateItem, UpdateChannel, UpdaterConfig,
};
use crate::infra::paths::AppPaths;
use futures_util::StreamExt;
use reqwest::header::{ETAG, IF_NONE_MATCH, USER_AGENT};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;

#[derive(Debug, Clone, Deserialize)]
pub struct GhRelease {
    pub tag_name: String,
    pub body: Option<String>,
    pub prerelease: bool,
    pub draft: bool,
    pub assets: Vec<GhAsset>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GhAsset {
    pub name: String,
    pub browser_download_url: String,
    pub size: u64,
}

#[derive(Debug)]
pub enum CheckUpdateOutcome {
    NotModified,
    UpToDate,
    Available {
        candidates: Vec<CandidateUpdate>,
        new_etag: Option<String>,
    },
}

pub fn current_target_triple() -> &'static str {
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    return "x86_64-pc-windows-msvc";
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    return "aarch64-apple-darwin";
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    return "x86_64-apple-darwin";
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    return "x86_64-unknown-linux-gnu";
    #[cfg(not(any(
        all(target_os = "windows", target_arch = "x86_64"),
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "x86_64"),
    )))]
    return "unknown";
}

pub fn apply_mirror_prefix(raw_url: &str, mirror_prefix: &str) -> String {
    let prefix = mirror_prefix.trim();
    if prefix.is_empty() {
        raw_url.to_string()
    } else {
        format!("{}/{raw_url}", prefix.trim_end_matches('/'))
    }
}

pub fn filter_releases(
    releases: Vec<GhRelease>,
    current_version: &str,
    cfg: &UpdaterConfig,
) -> Result<Vec<GhRelease>, AppError> {
    let current = Version::parse(current_version.trim_start_matches('v'))
        .map_err(|e| AppError::Update(format!("本地版本号无效: {e}")))?;

    Ok(releases
        .into_iter()
        .filter(|r| !r.draft)
        .filter(|r| cfg.channel == UpdateChannel::Beta || !r.prerelease)
        .filter(|r| !cfg.skipped_versions.contains(&r.tag_name))
        .filter(|r| {
            Version::parse(r.tag_name.trim_start_matches('v'))
                .map(|v| v > current)
                .unwrap_or(false)
        })
        .collect())
}

pub fn items_from_manifest(
    manifest: &ReleaseManifest,
    target_triple: &str,
) -> Vec<SelectableUpdateItem> {
    let mut items = Vec::new();
    for comp in &manifest.components {
        let spec = comp
            .targets
            .as_ref()
            .and_then(|map| map.get(target_triple))
            .or(comp.asset.as_ref());
        if let Some(asset) = spec {
            items.push(SelectableUpdateItem {
                id: comp.id.clone(),
                label: comp.label.clone(),
                version: comp.version.clone(),
                required: comp.required,
                selected: comp.required || comp.default_checked,
                install_subdir: comp.install_subdir.clone(),
                url: asset.url.clone(),
                size_bytes: asset.size_bytes,
                sha256: Some(asset.sha256.clone()),
            });
        }
    }
    items
}

pub fn items_from_release_assets(
    release: &GhRelease,
    target_triple: &str,
) -> Vec<SelectableUpdateItem> {
    release
        .assets
        .iter()
        .filter(|a| a.name != "release-manifest.json" && !a.name.ends_with(".sha256"))
        .map(|a| {
            let matches_target = a.name.contains(target_triple);
            SelectableUpdateItem {
                id: a.name.clone(),
                label: if matches_target {
                    format!("核心程序 ({})", a.name)
                } else {
                    a.name.clone()
                },
                version: release.tag_name.clone(),
                required: matches_target,
                selected: matches_target,
                install_subdir: None,
                url: a.browser_download_url.clone(),
                size_bytes: a.size,
                sha256: None,
            }
        })
        .collect()
}

pub async fn fetch_candidate_updates(
    owner: &str,
    repo: &str,
    current_version: &str,
    cfg: &UpdaterConfig,
) -> Result<CheckUpdateOutcome, AppError> {
    let url = format!("https://api.github.com/repos/{owner}/{repo}/releases?per_page=10");
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()?;

    let mut req = client.get(url).header(
        USER_AGENT,
        format!("zzjun4ai-{repo}-updater/{current_version}"),
    );
    if let Some(etag) = cfg.last_etag.as_deref()
        && !etag.is_empty()
    {
        req = req.header(IF_NONE_MATCH, etag);
    }

    let resp = req.send().await?;
    if resp.status() == reqwest::StatusCode::NOT_MODIFIED {
        return Ok(CheckUpdateOutcome::NotModified);
    }
    if !resp.status().is_success() {
        return Err(AppError::Update(format!(
            "GitHub API 返回 HTTP {}",
            resp.status()
        )));
    }

    let new_etag = resp
        .headers()
        .get(ETAG)
        .and_then(|v| v.to_str().ok())
        .map(ToOwned::to_owned);

    let raw_releases: Vec<GhRelease> = resp.json().await?;
    let filtered = filter_releases(raw_releases, current_version, cfg)?;
    if filtered.is_empty() {
        return Ok(CheckUpdateOutcome::UpToDate);
    }

    let target = current_target_triple();
    let mut candidates = Vec::new();
    for rel in filtered {
        let mut items = Vec::new();
        let mut notes = rel.body.clone().unwrap_or_default();

        if let Some(manifest_asset) = rel
            .assets
            .iter()
            .find(|a| a.name == "release-manifest.json")
        {
            let m_url =
                apply_mirror_prefix(&manifest_asset.browser_download_url, &cfg.mirror_prefix);
            if let Ok(m_resp) = client.get(m_url).send().await
                && let Ok(manifest) = m_resp.json::<ReleaseManifest>().await
            {
                items = items_from_manifest(&manifest, target);
                if !manifest.notes_markdown.is_empty() {
                    notes = manifest.notes_markdown;
                }
            }
        }
        if items.is_empty() {
            items = items_from_release_assets(&rel, target);
        }

        candidates.push(CandidateUpdate {
            version: rel.tag_name.trim_start_matches('v').to_string(),
            tag_name: rel.tag_name,
            prerelease: rel.prerelease,
            notes_markdown: notes,
            items,
        });
    }

    Ok(CheckUpdateOutcome::Available {
        candidates,
        new_etag,
    })
}

pub async fn download_and_verify(
    item: &SelectableUpdateItem,
    mirror_prefix: &str,
    staging_dir: &Path,
    on_progress: impl Fn(u64, u64) + Send,
) -> Result<PathBuf, AppError> {
    fs::create_dir_all(staging_dir)?;
    let filename = item.url.rsplit('/').next().unwrap_or("update-asset.bin");
    let dest = staging_dir.join(filename);
    let url = apply_mirror_prefix(&item.url, mirror_prefix);

    let resp = reqwest::get(&url).await?;
    if !resp.status().is_success() {
        return Err(AppError::Update(format!(
            "下载 {} 失败: HTTP {}",
            item.label,
            resp.status()
        )));
    }

    let total = resp.content_length().unwrap_or(item.size_bytes);
    let mut file = tokio::fs::File::create(&dest).await?;
    let mut hasher = Sha256::new();
    let mut downloaded = 0u64;
    let mut stream = resp.bytes_stream();

    while let Some(chunk) = stream.next().await {
        let bytes = chunk?;
        hasher.update(&bytes);
        file.write_all(&bytes).await?;
        downloaded = downloaded.saturating_add(bytes.len() as u64);
        on_progress(downloaded, total);
    }
    file.flush().await?;

    let actual_sha = format!("{:x}", hasher.finalize());
    if let Some(expected) = item.sha256.as_deref()
        && !expected.trim().is_empty()
        && !actual_sha.eq_ignore_ascii_case(expected.trim())
    {
        let _ = tokio::fs::remove_file(&dest).await;
        return Err(AppError::Update(format!(
            "SHA-256 校验失败（期望 {expected}，实际 {actual_sha}）"
        )));
    }
    Ok(dest)
}

/// 解压 zip 更新包或直接使用原始可执行文件并执行 self-replace
pub fn install_downloaded_item(
    item: &SelectableUpdateItem,
    downloaded_file: &Path,
    paths: &AppPaths,
) -> Result<bool, AppError> {
    if let Some(subdir) = item.install_subdir.as_deref() {
        let target_dir = match subdir {
            "themes" => paths.themes_dir.clone(),
            other => paths.data_dir.join(other),
        };
        extract_zip(downloaded_file, &target_dir)?;
        return Ok(false);
    }

    let backup_dir = paths.updates_dir.join("backup");
    fs::create_dir_all(&backup_dir)?;

    let exe_to_apply = if downloaded_file
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
    {
        let extract_dir = paths.updates_dir.join("staging").join("extracted");
        if extract_dir.exists() {
            fs::remove_dir_all(&extract_dir)?;
        }
        extract_zip(downloaded_file, &extract_dir)?;
        find_executable(&extract_dir)
            .ok_or_else(|| AppError::Update("更新压缩包中未找到可执行文件".to_string()))?
    } else {
        downloaded_file.to_path_buf()
    };

    let current_exe = std::env::current_exe()
        .map_err(|e| AppError::Update(format!("无法定位当前可执行文件: {e}")))?;
    let bak = backup_dir.join(
        current_exe
            .file_name()
            .unwrap_or_else(|| std::ffi::OsStr::new("app.bak")),
    );
    let _ = fs::copy(&current_exe, &bak);

    self_replace::self_replace(&exe_to_apply)
        .map_err(|e| AppError::Update(format!("原子替换主程序失败: {e}")))?;
    Ok(true)
}

fn extract_zip(zip_path: &Path, dest_dir: &Path) -> Result<(), AppError> {
    fs::create_dir_all(dest_dir)?;
    let file = File::open(zip_path)?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| AppError::Update(format!("读取压缩包失败: {e}")))?;
    archive
        .extract(dest_dir)
        .map_err(|e| AppError::Update(format!("解压压缩包失败: {e}")))?;
    Ok(())
}

fn find_executable(dir: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            let is_exe = cfg!(windows)
                && path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"));
            if is_exe || !cfg!(windows) {
                return Some(path);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_release(tag: &str, prerelease: bool) -> GhRelease {
        GhRelease {
            tag_name: tag.to_string(),
            body: Some("notes".to_string()),
            prerelease,
            draft: false,
            assets: vec![],
        }
    }

    #[test]
    fn filters_channels_versions_and_skips() {
        let releases = vec![
            sample_release("v0.1.0", false),
            sample_release("v0.2.0", false),
            sample_release("v0.3.0-beta.1", true),
            sample_release("v0.4.0", false),
        ];
        let mut cfg = UpdaterConfig::default();
        cfg.skipped_versions.push("v0.2.0".to_string());

        let stable = filter_releases(releases.clone(), "0.1.0", &cfg).unwrap();
        assert_eq!(stable.len(), 1);
        assert_eq!(stable[0].tag_name, "v0.4.0");

        cfg.channel = UpdateChannel::Beta;
        let beta = filter_releases(releases, "0.1.0", &cfg).unwrap();
        assert_eq!(beta.len(), 2);
    }

    #[test]
    fn mirror_prefix_rewrites_cleanly() {
        let url = "https://github.com/zzjun4ai/app/releases/download/v1.0.0/app.zip";
        assert_eq!(apply_mirror_prefix(url, ""), url);
        assert_eq!(
            apply_mirror_prefix(url, "https://mirror.example.com/"),
            format!("https://mirror.example.com/{url}")
        );
    }
}
