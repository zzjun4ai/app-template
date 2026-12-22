use crate::core::error::AppError;
use crate::core::models::{
    AppSettings, TaskItem, TaskPriority, UpdaterConfig, WebDavConfig, WindowState,
};
use crate::infra::paths::{AppPaths, write_atomic};
use chrono::{DateTime, Utc};
use rusqlite::{Connection, params};
use serde::{Serialize, de::DeserializeOwned};
use std::fs;
use std::path::Path;
use uuid::Uuid;

/// 原子 TOML/JSON 配置文件读写封装
#[derive(Debug, Clone)]
pub struct ConfigStore {
    paths: AppPaths,
}

impl ConfigStore {
    pub fn new(paths: AppPaths) -> Self {
        Self { paths }
    }

    pub fn load_settings(&self) -> Result<AppSettings, AppError> {
        load_toml_or_default(&self.paths.settings_file())
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), AppError> {
        save_toml_atomic(&self.paths.settings_file(), settings)
    }

    pub fn load_webdav(&self) -> Result<WebDavConfig, AppError> {
        load_toml_or_default(&self.paths.webdav_file())
    }

    pub fn save_webdav(&self, cfg: &WebDavConfig) -> Result<(), AppError> {
        save_toml_atomic(&self.paths.webdav_file(), cfg)
    }

    pub fn load_updater(&self) -> Result<UpdaterConfig, AppError> {
        load_toml_or_default(&self.paths.updater_file())
    }

    pub fn save_updater(&self, cfg: &UpdaterConfig) -> Result<(), AppError> {
        save_toml_atomic(&self.paths.updater_file(), cfg)
    }

    pub fn load_window_state(&self) -> WindowState {
        fs::read_to_string(self.paths.window_state_file())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    #[allow(dead_code)]
    pub fn save_window_state(&self, state: &WindowState) -> Result<(), AppError> {
        let json = serde_json::to_vec_pretty(state)
            .map_err(|e| AppError::Config(format!("序列化窗口状态失败: {e}")))?;
        write_atomic(&self.paths.window_state_file(), &json)
    }
}

fn load_toml_or_default<T: DeserializeOwned + Default>(path: &Path) -> Result<T, AppError> {
    if !path.exists() {
        return Ok(T::default());
    }
    let raw = fs::read_to_string(path)?;
    toml::from_str(&raw).map_err(|e| AppError::Config(format!("解析 {} 失败: {e}", path.display())))
}

fn save_toml_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), AppError> {
    let raw =
        toml::to_string_pretty(value).map_err(|e| AppError::Config(format!("序列化失败: {e}")))?;
    write_atomic(path, raw.as_bytes())
}

/// 打开低内存治理后的 SQLite 连接并确保 schema 就绪
pub fn open_database(db_path: &Path) -> Result<Connection, AppError> {
    if let Some(parent) = db_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let conn = Connection::open(db_path)?;
    conn.execute_batch(
        "
        PRAGMA journal_mode = WAL;
        PRAGMA synchronous = NORMAL;
        PRAGMA cache_size = -4000;
        PRAGMA mmap_size = 0;
        PRAGMA temp_store = MEMORY;
        PRAGMA busy_timeout = 5000;
        PRAGMA foreign_keys = ON;

        CREATE TABLE IF NOT EXISTS tasks (
            id TEXT PRIMARY KEY NOT NULL,
            title TEXT NOT NULL,
            completed INTEGER NOT NULL DEFAULT 0,
            priority TEXT NOT NULL DEFAULT 'medium',
            updated_at TEXT NOT NULL
        );
        ",
    )?;
    Ok(conn)
}

/// 生成单文件一致性 SQLite 快照，严禁直接上传运行中的 app.db
pub fn create_sqlite_snapshot(live_db: &Path, snapshot_path: &Path) -> Result<(), AppError> {
    if snapshot_path.exists() {
        fs::remove_file(snapshot_path)?;
    }
    if let Some(parent) = snapshot_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let conn = open_database(live_db)?;
    let target = snapshot_path.to_string_lossy().replace('\'', "''");
    conn.execute_batch(&format!("VACUUM INTO '{target}';"))?;
    Ok(())
}

pub fn list_tasks(db_path: &Path) -> Result<Vec<TaskItem>, AppError> {
    let conn = open_database(db_path)?;
    let mut stmt = conn.prepare(
        "SELECT id, title, completed, priority, updated_at FROM tasks ORDER BY updated_at DESC",
    )?;
    let rows = stmt.query_map([], |row| {
        let id: String = row.get(0)?;
        let title: String = row.get(1)?;
        let completed: i64 = row.get(2)?;
        let priority_raw: String = row.get(3)?;
        let updated_raw: String = row.get(4)?;
        let priority = match priority_raw.as_str() {
            "low" => TaskPriority::Low,
            "high" => TaskPriority::High,
            _ => TaskPriority::Medium,
        };
        let updated_at = DateTime::parse_from_rfc3339(&updated_raw)
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now());
        Ok(TaskItem {
            id,
            title,
            completed: completed != 0,
            priority,
            updated_at,
        })
    })?;
    let mut items = Vec::new();
    for item in rows {
        items.push(item?);
    }
    Ok(items)
}

pub fn insert_task(
    db_path: &Path,
    title: &str,
    priority: TaskPriority,
) -> Result<TaskItem, AppError> {
    let item = TaskItem {
        id: Uuid::new_v4().to_string(),
        title: title.trim().to_string(),
        completed: false,
        priority,
        updated_at: Utc::now(),
    };
    let priority_str = match item.priority {
        TaskPriority::Low => "low",
        TaskPriority::Medium => "medium",
        TaskPriority::High => "high",
    };
    let conn = open_database(db_path)?;
    conn.execute(
        "INSERT INTO tasks (id, title, completed, priority, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            item.id,
            item.title,
            i64::from(item.completed),
            priority_str,
            item.updated_at.to_rfc3339(),
        ],
    )?;
    Ok(item)
}

pub fn toggle_task(db_path: &Path, id: &str, completed: bool) -> Result<(), AppError> {
    let conn = open_database(db_path)?;
    conn.execute(
        "UPDATE tasks SET completed = ?1, updated_at = ?2 WHERE id = ?3",
        params![i64::from(completed), Utc::now().to_rfc3339(), id],
    )?;
    Ok(())
}

pub fn delete_task(db_path: &Path, id: &str) -> Result<(), AppError> {
    let conn = open_database(db_path)?;
    conn.execute("DELETE FROM tasks WHERE id = ?1", params![id])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sqlite_crud_and_snapshot_work() {
        let tmp = tempfile::tempdir().unwrap();
        let db = tmp.path().join("app.db");
        let snap = tmp.path().join("snapshot.db");

        let created = insert_task(&db, "验证 gpui-fast", TaskPriority::High).unwrap();
        let tasks = list_tasks(&db).unwrap();
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].title, "验证 gpui-fast");

        toggle_task(&db, &created.id, true).unwrap();
        let tasks = list_tasks(&db).unwrap();
        assert!(tasks[0].completed);

        create_sqlite_snapshot(&db, &snap).unwrap();
        let snap_tasks = list_tasks(&snap).unwrap();
        assert_eq!(snap_tasks.len(), 1);
        assert!(snap_tasks[0].completed);

        delete_task(&db, &created.id).unwrap();
        assert!(list_tasks(&db).unwrap().is_empty());
    }
}
