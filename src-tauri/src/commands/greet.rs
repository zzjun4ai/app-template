use tauri::State;
use tracing::info;

use crate::state::AppState;

#[tauri::command]
pub fn greet(name: &str, state: State<AppState>) -> String {
    info!("greet called with name: {}", name);
    let mut counter = state.counter.lock().unwrap();
    *counter += 1;
    format!("Hello, {}! You've been greeted from Rust! (call #{})", name, counter)
}
