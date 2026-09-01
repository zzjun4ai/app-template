import { GreetButton } from "../components/GreetButton";
import { TodoList } from "../components/TodoList";
import { IpFetcher } from "../components/IpFetcher";
import { useCounterStore } from "../store/useCounterStore";

export function Home() {
  const count = useCounterStore((s) => s.count);
  const increment = useCounterStore((s) => s.increment);

  return (
    <main>
      <h1>Tauri + React Template</h1>

      <section>
        <h2>Zustand Counter</h2>
        <p>Count: {count}</p>
        <button onClick={increment}>+1</button>
      </section>

      <section>
        <GreetButton />
      </section>

      <section>
        <TodoList />
      </section>

      <section>
        <IpFetcher />
      </section>
    </main>
  );
}
