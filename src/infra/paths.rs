use crate::core::error::AppError;
use directories::BaseDirs;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

/// 跨平台标准化目录管理器：严格使用 `zzjun4ai.<app>.desktop` 字面目录名
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub app_id: String,
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub themes_dir: PathBuf,
    pub state_dir: PathBuf,
    pub sync_dir: PathBuf,
    pub conflicts_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub updates_dir: PathBuf,
    pub is_portable: bool,
}

impl AppPaths {
    /// 解析标准目录（优先级：ZZJUN4AI_APP_HOME -> 便携模式 -> BaseDirs）
    pub fn resolve(app_slug: &str) -> Result<Self, AppError> {
        let slug = validate_slug(app_slug)?;
        let app_id = format!("zzjun4ai.{slug}.desktop");

        if let Ok(custom_home) = std::env::var("ZZJUN4AI_APP_HOME") {
            let trimmed = custom_home.trim();
            if !trimmed.is_empty() {
                return Self::from_unified_root(app_id, PathBuf::from(trimmed), true);
            }
        }

        if let Ok(exe_path) = std::env::current_exe()
            && let Some(exe_dir) = exe_path.parent()
        {
            let portable_flag = exe_dir.join("portable.flag");
            let portable_root = exe_dir.join(&app_id);
            if portable_flag.exists() || portable_root.exists() {
                return Self::from_unified_root(app_id, portable_root, true);
            }
        }

        let base_dirs = BaseDirs::new()
            .ok_or_else(|| AppError::Paths("无法获取操作系统用户目录".to_string()))?;

        #[cfg(target_os = "windows")]
        let (config_root, data_root, local_root) = (
            base_dirs.config_dir().join(&app_id),
            base_dirs.config_dir().join(&app_id),
            base_dirs.cache_dir().join(&app_id),
        );

        #[cfg(target_os = "macos")]
        let (config_root, data_root, local_root) = (
            base_dirs.config_dir().join(&app_id),
            base_dirs.data_dir().join(&app_id),
            base_dirs.cache_dir().join(&app_id),
        );

        #[cfg(all(unix, not(target_os = "macos")))]
        let (config_root, data_root, local_root) = (
            base_dirs.config_dir().join(&app_id),
            base_dirs.data_dir().join(&app_id),
            base_dirs.cache_dir().join(&app_id),
        );

        Self::build(app_id, config_root, data_root, local_root, false)
    }

    pub fn from_unified_root(
        app_id: String,
        root: PathBuf,
        is_portable: bool,
    ) -> Result<Self, AppError> {
        let base = if root.file_name().and_then(|n| n.to_str()) == Some(app_id.as_str()) {
            root
        } else {
            root.join(&app_id)
        };
        Self::build(app_id, base.clone(), base.clone(), base, is_portable)
    }

    fn build(
        app_id: String,
        config_root: PathBuf,
        data_root: PathBuf,
        local_root: PathBuf,
        is_portable: bool,
    ) -> Result<Self, AppError> {
        let paths = Self {
            app_id,
            config_dir: config_root.join("config"),
            data_dir: data_root.join("data"),
            themes_dir: data_root.join("themes"),
            state_dir: data_root.join("state"),
            sync_dir: data_root.join("sync"),
            conflicts_dir: data_root.join("sync").join("conflicts"),
            cache_dir: local_root.join("cache"),
            logs_dir: local_root.join("logs"),
            updates_dir: local_root.join("updates"),
            is_portable,
        };
        paths.ensure_dirs()?;
        Ok(paths)
    }

    pub fn ensure_dirs(&self) -> Result<(), AppError> {
        for dir in [
            &self.config_dir,
            &self.data_dir,
            &self.data_dir.join("blobs"),
            &self.themes_dir,
            &self.state_dir,
            &self.sync_dir,
            &self.conflicts_dir,
            &self.cache_dir,
            &self.logs_dir,
            &self.updates_dir.join("staging"),
            &self.updates_dir.join("backup"),
        ] {
            fs::create_dir_all(dir)?;
        }
        Ok(())
    }

    pub fn settings_file(&self) -> PathBuf {
        self.config_dir.join("settings.toml")
    }
    pub fn webdav_file(&self) -> PathBuf {
        self.config_dir.join("webdav.toml")
    }
    pub fn updater_file(&self) -> PathBuf {
        self.config_dir.join("updater.toml")
    }
    pub fn db_file(&self) -> PathBuf {
        self.data_dir.join("app.db")
    }
    pub fn window_state_file(&self) -> PathBuf {
        self.state_dir.join("window.json")
    }
    pub fn lock_file(&self) -> PathBuf {
        self.state_dir.join("app.lock")
    }
    pub fn sync_manifest_file(&self) -> PathBuf {
        self.sync_dir.join("manifest.json")
    }
}

fn validate_slug(app_slug: &str) -> Result<String, AppError> {
    let slug = app_slug.trim().to_ascii_lowercase();
    if slug.is_empty() || !slug.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(AppError::Paths(format!("非法的应用短名: {app_slug}")));
    }
    Ok(slug)
}

/// 原子写入：先写入同目录临时文件并 fsync，再 rename 覆盖目标，防止断电损坏配置
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), AppError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp_name = format!(
        ".{}.tmp.{}",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("file"),
        std::process::id()
    );
    let tmp_path = path.with_file_name(tmp_name);
    {
        let mut file = File::create(&tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }
    fs::rename(&tmp_path, path)?;
    Ok(())
}

/// 统计指定目录总字节数
pub fn dir_size_bytes(dir: &Path) -> u64 {
    let mut total = 0u64;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                total = total.saturating_add(dir_size_bytes(&path));
            } else if let Ok(meta) = entry.metadata() {
                total = total.saturating_add(meta.len());
            }
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_slug() {
        assert!(validate_slug("").is_err());
        assert!(validate_slug("bad/slug").is_err());
        assert!(validate_slug("notes app").is_err());
        assert_eq!(validate_slug("Notes-1").unwrap(), "notes-1");
    }

    #[test]
    fn unified_root_uses_literal_app_id() {
        let tmp = tempfile::tempdir().unwrap();
        let app_id = "zzjun4ai.notes.desktop".to_string();
        let paths =
            AppPaths::from_unified_root(app_id.clone(), tmp.path().to_path_buf(), true).unwrap();
        assert_eq!(paths.app_id, app_id);
        assert!(paths.config_dir.starts_with(tmp.path().join(&app_id)));
        assert!(paths.db_file().parent().unwrap().exists());
        assert!(paths.updates_dir.join("staging").exists());
    }

    #[test]
    fn write_atomic_creates_and_overwrites() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("config").join("settings.toml");
        write_atomic(&target, b"schema_version = 1\n").unwrap();
        write_atomic(&target, b"schema_version = 2\n").unwrap();
        let content = fs::read_to_string(&target).unwrap();
        assert_eq!(content, "schema_version = 2\n");
    }
}
