//! 应用身份元数据：新应用只需通过 scripts/init-app.ps1 或修改本文件即可全局切换标识。

pub const APP_SLUG: &str = "template";
pub const APP_NAME: &str = "zzjun4ai App Template";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB_OWNER: &str = "zzjun4ai";
pub const GITHUB_REPO: &str = "app-template";

/// 标准应用唯一标识（用于数据目录、系统钥匙串与 WebDAV 远端命名空间）
#[allow(dead_code)]
pub fn app_id() -> String {
    format!("zzjun4ai.{APP_SLUG}.desktop")
}
