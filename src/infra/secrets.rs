use crate::core::error::AppError;
use keyring::Entry;

const WEBDAV_PASSWORD_KEY: &str = "webdav_password";
const GITHUB_TOKEN_KEY: &str = "github_token";

/// 操作系统钥匙串封装（Windows Credential Manager / macOS Keychain / Linux Secret Service）
pub struct SecretStore;

impl SecretStore {
    pub fn set_webdav_password(app_id: &str, password: &str) -> Result<(), AppError> {
        Self::set(app_id, WEBDAV_PASSWORD_KEY, password)
    }

    pub fn get_webdav_password(app_id: &str) -> Result<Option<String>, AppError> {
        Self::get(app_id, WEBDAV_PASSWORD_KEY)
    }

    pub fn delete_webdav_password(app_id: &str) -> Result<(), AppError> {
        Self::delete(app_id, WEBDAV_PASSWORD_KEY)
    }

    #[allow(dead_code)]
    pub fn get_github_token(app_id: &str) -> Result<Option<String>, AppError> {
        Self::get(app_id, GITHUB_TOKEN_KEY)
    }

    fn set(service: &str, account: &str, secret: &str) -> Result<(), AppError> {
        let entry = Entry::new(service, account)
            .map_err(|e| AppError::Secret(format!("创建钥匙串条目失败: {e}")))?;
        entry
            .set_password(secret)
            .map_err(|e| AppError::Secret(format!("写入钥匙串失败: {e}")))
    }

    fn get(service: &str, account: &str) -> Result<Option<String>, AppError> {
        let entry = Entry::new(service, account)
            .map_err(|e| AppError::Secret(format!("创建钥匙串条目失败: {e}")))?;
        match entry.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => Err(AppError::Secret(format!("读取钥匙串失败: {err}"))),
        }
    }

    fn delete(service: &str, account: &str) -> Result<(), AppError> {
        let entry = Entry::new(service, account)
            .map_err(|e| AppError::Secret(format!("创建钥匙串条目失败: {e}")))?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(AppError::Secret(format!("删除钥匙串凭据失败: {err}"))),
        }
    }
}
