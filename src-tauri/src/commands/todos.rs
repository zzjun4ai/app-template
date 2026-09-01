use std::sync::Mutex;
use tauri::State;

use crate::error::AppError;
use crate::models::Todo;

pub struct TodoStore(pub Mutex<Vec<Todo>>);

#[tauri::command]
pub fn get_todos(store: State<TodoStore>) -> Vec<Todo> {
    store.0.lock().unwrap().clone()
}

#[tauri::command]
pub fn add_todo(title: String, store: State<TodoStore>) -> Result<Todo, AppError> {
    let todo = Todo::new(title);
    store.0.lock().unwrap().push(todo.clone());
    Ok(todo)
}

#[tauri::command]
pub fn toggle_todo(id: String, store: State<TodoStore>) -> Result<(), AppError> {
    let id = uuid::Uuid::parse_str(&id).map_err(|e| AppError::Anyhow(e.into()))?;
    let mut todos = store.0.lock().unwrap();
    if let Some(todo) = todos.iter_mut().find(|t| t.id == id) {
        todo.completed = !todo.completed;
    }
    Ok(())
}

#[tauri::command]
pub fn delete_todo(id: String, store: State<TodoStore>) -> Result<(), AppError> {
    let id = uuid::Uuid::parse_str(&id).map_err(|e| AppError::Anyhow(e.into()))?;
    let mut todos = store.0.lock().unwrap();
    todos.retain(|t| t.id != id);
    Ok(())
}
