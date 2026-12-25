export type Weekday = "sun" | "mon" | "tue" | "wed" | "thu" | "fri" | "sat";

export type Repeat =
  | { kind: "daily" }
  | { kind: "weekly"; weekdays: Weekday[] }
  | { kind: "monthly" };

export interface CalendarEvent {
  title: string;
  start: string;
  repeat: Repeat;
}

const WEEKDAYS: readonly Weekday[] = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];
const DAY_MS = 24 * 60 * 60 * 1000;

function parseDate(text: string): Date {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(text);
  if (!match) {
    throw new Error(`Invalid date: ${text}`);
  }
  const date = new Date(Date.UTC(Number(match[1]), Number(match[2]) - 1, Number(match[3])));
  if (formatDate(date) !== text) {
    throw new Error(`Invalid date: ${text}`);
  }
  return date;
}

function formatDate(date: Date): string {
  return date.toISOString().slice(0, 10);
}

function daysInMonth(year: number, month: number): number {
  return new Date(Date.UTC(year, month + 1, 0)).getUTCDate();
}

function* eachDay(from: Date, to: Date): Generator<Date> {
  for (let time = from.getTime(); time <= to.getTime(); time += DAY_MS) {
    yield new Date(time);
  }
}

function occursOn(date: Date, start: Date, repeat: Repeat): boolean {
  switch (repeat.kind) {
    case "daily":
      return true;
    case "weekly":
      return repeat.weekdays.includes(WEEKDAYS[date.getUTCDay()]);
    case "monthly": {
      const lastDay = daysInMonth(date.getUTCFullYear(), date.getUTCMonth());
      return date.getUTCDate() === Math.min(start.getUTCDate(), lastDay);
    }
  }
}

export function listOccurrences(event: CalendarEvent, from: string, to: string): string[] {
  const start = parseDate(event.start);
  const rangeStart = parseDate(from);
  const first = rangeStart > start ? rangeStart : start;

  return [...eachDay(first, parseDate(to))]
    .filter((date) => occursOn(date, start, event.repeat))
    .map(formatDate);
}
