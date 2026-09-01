use tracing::info;

use crate::error::AppError;

#[derive(serde::Deserialize)]
pub struct HttpBinResponse {
    pub origin: String,
    pub url: String,
}

#[tauri::command]
pub async fn fetch_ip() -> Result<HttpBinResponse, AppError> {
    info!("fetching IP from httpbin");
    let resp = reqwest::get("https://httpbin.org/get").await?.json().await?;
    Ok(resp)
}
