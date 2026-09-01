use std::sync::Mutex;
use uuid::Uuid;

pub struct AppState {
    pub session_id: Uuid,
    pub counter: Mutex<i64>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            session_id: Uuid::new_v4(),
            counter: Mutex::new(0),
        }
    }
}
