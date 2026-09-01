import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";

export function GreetButton() {
  const [msg, setMsg] = useState("");

  async function handleGreet() {
    setMsg(await invoke<string>("greet", { name: "World" }));
  }

  return (
    <div>
      <button onClick={handleGreet}>Greet from Rust</button>
      {msg && <p>{msg}</p>}
    </div>
  );
}
