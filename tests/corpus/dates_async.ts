declare function later(f: () => i64): void;
declare function loadNum(n: i64): Promise<i64>;

type Meeting = { readonly title: string; readonly at: Temporal.ZonedDateTime; readonly lasts?: Temporal.Duration };

class Diary {
  meetings: Meeting[] = [];
  readonly first: Temporal.PlainDate;
  constructor(first: Temporal.PlainDate) {
    this.first = first;
  }
  add(title: string, at: Temporal.ZonedDateTime, lasts: Temporal.Duration | null): void {
    this.meetings.push(lasts === null ? { title, at } : { title, at, lasts });
  }
  shown(): string {
    const sorted = [...this.meetings].sort((a, b) => Temporal.ZonedDateTime.compare(a.at, b.at));
    return sorted.map((m) => `${m.title} ${m.at} ${m.lasts?.toString() ?? "open"} ${this.first.until(m.at).days}`).join("; ");
  }
}

function small(n: i64): i64 {
  return n % 1000;
}

export async function diary(n: i64): Promise<string> {
  const first = Temporal.Now.plainDateISO();
  const d = new Diary(first);
  const at = first.toZonedDateTime({ timeZone: "Europe/London", plainTime: { hour: 9, minute: 30 } });
  d.add("a", at.add({ hours: small(n) }), Temporal.Duration.from("PT45M"));
  const waited = await loadNum(small(n));
  d.add("b", at.subtract({ days: small(waited) }), null);
  const { hour, dayOfWeek } = at;
  const more = await loadNum(3);
  d.add("c", at.add({ months: small(more) }), Temporal.Duration.from({ minutes: 90 }).round({ largestUnit: "hour" }));
  return `${hour} ${dayOfWeek} ${d.shown()}`;
}

export function keptDates(n: i64): string {
  const day = Temporal.PlainDate.from("2026-02-27").add({ days: small(n) });
  later(() => day.add({ months: 1 }).dayOfYear);
  later(() => day.year);
  return day.toString();
}

export function printed(n: i64): void {
  const day = Temporal.PlainDate.from({ year: 2026, month: 1, day: 1 }).add({ days: small(n) });
  const none: Temporal.PlainDate | null = n > 0 ? null : day;
  console.log("day", day, none, day.toPlainDateTime("12:00"));
}

export function parsedOrNull(n: i64): string {
  const read = (text: string): Temporal.PlainDate | null => {
    try {
      return Temporal.PlainDate.from(text);
    } catch (e) {
      return null;
    }
  };
  const all = ["2026-01-05", "soon", "2026-02-30", "2026-12-31"];
  const days = all.map((t) => read(t));
  const found = days.filter((d) => d !== null).length;
  return `${found} ${days[0]?.dayOfWeek ?? 0} ${days[1]?.dayOfWeek ?? 0} ${n}`;
}

export function agenda(n: i64): string {
  const start = Temporal.PlainDate.from("2026-03-01").add({ weeks: small(n) });
  const counts = new Map<string, i64>();
  for (let i = 0; i < 60; i++) {
    const month = start.add({ days: i }).toString().slice(0, 7);
    counts.set(month, (counts.get(month) ?? 0) + 1);
  }
  return [...counts].map(([month, count]) => `${month}:${count}`).join(" ");
}
