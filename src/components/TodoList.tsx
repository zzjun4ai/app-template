import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";

interface Todo {
  id: string;
  title: string;
  completed: boolean;
  created_at: string;
}

export function TodoList() {
  const [todos, setTodos] = useState<Todo[]>([]);
  const [title, setTitle] = useState("");

  async function load() {
    setTodos(await invoke<Todo[]>("get_todos"));
  }

  useEffect(() => {
    load();
  }, []);

  async function add() {
    if (!title.trim()) return;
    await invoke("add_todo", { title });
    setTitle("");
    load();
  }

  async function toggle(id: string) {
    await invoke("toggle_todo", { id });
    load();
  }

  async function remove(id: string) {
    await invoke("delete_todo", { id });
    load();
  }

  return (
    <div>
      <h2>Todos</h2>
      <div>
        <input value={title} onChange={(e) => setTitle(e.target.value)} placeholder="New todo…" />
        <button onClick={add}>Add</button>
      </div>
      <ul>
        {todos.map((t) => (
          <li key={t.id} style={{ textDecoration: t.completed ? "line-through" : undefined }}>
            <span onClick={() => toggle(t.id)} style={{ cursor: "pointer" }}>
              {t.title}
            </span>
            <button onClick={() => remove(t.id)}>✕</button>
          </li>
        ))}
      </ul>
    </div>
  );
}
