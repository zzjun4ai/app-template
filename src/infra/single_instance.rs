use crate::core::error::AppError;
use std::fs::{File, OpenOptions};
use std::path::Path;

/// 跨平台单实例进程锁：防止多开争抢 SQLite WAL 与 WebDAV 上传
pub struct SingleInstanceGuard {
    _file: File,
}

impl SingleInstanceGuard {
    pub fn acquire(lock_path: &Path) -> Result<Self, AppError> {
        if let Some(parent) = lock_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(lock_path)?;

        match file.try_lock() {
            Ok(()) => Ok(Self { _file: file }),
            Err(std::fs::TryLockError::WouldBlock) => {
                Err(AppError::AlreadyRunning(lock_path.display().to_string()))
            }
            Err(std::fs::TryLockError::Error(err)) => Err(AppError::Io(err)),
        }
    }
}
