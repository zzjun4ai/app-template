use thiserror::Error;

/// 应用统一错误类型（严禁在核心/基础设施层吞掉错误或滥用 unwrap）
#[derive(Debug, Error)]
pub enum AppError {
    #[error("路径解析失败: {0}")]
    Paths(String),

    #[error("应用已在运行: {0}")]
    AlreadyRunning(String),

    #[error("本地文件读写失败: {0}")]
    Io(#[from] std::io::Error),

    #[error("配置序列化失败: {0}")]
    Config(String),

    #[error("数据库错误: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("系统钥匙串访问失败: {0}")]
    Secret(String),

    #[error("WebDAV 同步失败: {0}")]
    WebDav(String),

    #[error("应用更新失败: {0}")]
    Update(String),

    #[error("网络请求失败: {0}")]
    Network(#[from] reqwest::Error),

    #[allow(dead_code)]
    #[error("内部任务失败: {0}")]
    Internal(String),
}

impl AppError {
    /// 面向 UI 展示的可操作中文错误提示
    pub fn user_message(&self) -> String {
        match self {
            AppError::WebDav(msg) if msg.contains("401") || msg.contains("Unauthorized") => {
                "WebDAV 认证失败，请检查用户名与系统钥匙串中的密码".to_string()
            }
            AppError::WebDav(msg) if msg.contains("404") => {
                "WebDAV 远端路径不存在，请检查服务器地址与根目录设置".to_string()
            }
            AppError::Network(_) => "网络连接异常，请检查网络或代理设置后重试".to_string(),
            AppError::Update(msg) if msg.contains("SHA-256") => {
                format!("{msg}，已自动删除损坏安装包")
            }
            other => other.to_string(),
        }
    }
}
