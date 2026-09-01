mod commands;
mod error;
mod models;
mod state;

use commands::{greet, http, todos};
use state::AppState;
use todos::TodoStore;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .manage(AppState::new())
        .manage(TodoStore(Default::default()))
        .invoke_handler(tauri::generate_handler![
            greet::greet,
            todos::get_todos,
            todos::add_todo,
            todos::toggle_todo,
            todos::delete_todo,
            http::fetch_ip,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
