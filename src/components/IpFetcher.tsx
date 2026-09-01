import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";

export function IpFetcher() {
  const [data, setData] = useState<{ origin: string; url: string } | null>(null);

  async function fetchIp() {
    setData(await invoke<{ origin: string; url: string }>("fetch_ip"));
  }

  return (
    <div>
      <button onClick={fetchIp}>Fetch IP from httpbin</button>
      {data && (
        <pre>{JSON.stringify(data, null, 2)}</pre>
      )}
    </div>
  );
}
