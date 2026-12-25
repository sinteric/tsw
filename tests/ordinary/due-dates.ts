export interface Task {
  title: string;
  due?: string;
}

export type Group = "overdue" | "today" | "thisWeek" | "later" | "noDate";

export interface DatedTask extends Task {
  when: string;
}

const MS_PER_DAY = 86_400_000;

function toDayNumber(date: string): number {
  return Date.parse(`${date}T00:00:00Z`) / MS_PER_DAY;
}

function plural(days: number): string {
  return days === 1 ? "1 day" : `${days} days`;
}

function describe(days: number): string {
  if (days === 0) return "due today";
  if (days === 1) return "due tomorrow";
  if (days === -1) return "due yesterday";
  return days > 0 ? `due in ${plural(days)}` : `${plural(-days)} overdue`;
}

export function groupTasks(tasks: readonly Task[], today: string): Record<Group, DatedTask[]> {
  const groups: Record<Group, DatedTask[]> = {
    overdue: [],
    today: [],
    thisWeek: [],
    later: [],
    noDate: [],
  };
  const todayNumber = toDayNumber(today);
  const weekday = new Date(`${today}T00:00:00Z`).getUTCDay();
  const daysLeftInWeek = (7 - weekday) % 7;

  for (const task of tasks) {
    if (!task.due) {
      groups.noDate.push({ ...task, when: "no due date" });
      continue;
    }
    const days = toDayNumber(task.due) - todayNumber;
    const group: Group =
      days < 0 ? "overdue" : days === 0 ? "today" : days <= daysLeftInWeek ? "thisWeek" : "later";
    groups[group].push({ ...task, when: describe(days) });
  }

  for (const list of Object.values(groups)) {
    list.sort((a, b) => (a.due ?? "").localeCompare(b.due ?? ""));
  }
  return groups;
}
