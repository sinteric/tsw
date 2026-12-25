export type Status = "todo" | "doing" | "done";

export type Priority = 1 | 2 | 3;

export interface Task {
  id: string;
  title: string;
  status: Status;
  assignee?: string;
  priority: Priority;
}

export function moveTask(tasks: readonly Task[], id: string, status: Status): Task[] {
  if (!tasks.some((task) => task.id === id)) {
    throw new Error(`Unknown task: ${id}`);
  }
  return tasks.map((task) => (task.id === id ? { ...task, status } : task));
}

export function countByStatus(tasks: readonly Task[]): Record<Status, number> {
  const counts: Record<Status, number> = { todo: 0, doing: 0, done: 0 };
  for (const { status } of tasks) {
    counts[status]++;
  }
  return counts;
}

export function openTasksFor(tasks: readonly Task[], assignee: string): Task[] {
  return tasks
    .filter((task) => task.assignee === assignee && task.status !== "done")
    .sort((a, b) => b.priority - a.priority);
}
