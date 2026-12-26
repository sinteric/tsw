function tasks(n: i64): Task[] {
  const all: Task[] = [
    { id: "a", title: "write", status: "todo", assignee: "kim", priority: 1 },
    { id: "b", title: "read", status: "doing", priority: 3 },
    { id: "c", title: "check", status: "done", assignee: "kim", priority: 2 },
    { id: "d", title: "send", status: "doing", assignee: "kim", priority: 3 },
    { id: "e", title: "plan", status: "todo", assignee: "lee", priority: 2 },
  ];
  return all.filter((_, i) => (n >> i) % 2 === 0);
}

export function moved(n: i64): string {
  const ids = ["a", "b", "c", "x"];
  try {
    const after = moveTask(tasks(n), ids[((n % 4) + 4) % 4] ?? "a", "done");
    return after.map((t) => `${t.id}:${t.status}:${t.priority}`).join();
  } catch (e) {
    return e instanceof Error ? e.message : "?";
  }
}

export function counted(n: i64): string {
  const by = countByStatus(tasks(n));
  return `${by.todo} ${by.doing} ${by.done}`;
}

export function open(n: i64): string {
  return openTasksFor(tasks(n), "kim").map((t) => `${t.title}${t.priority}`).join();
}
