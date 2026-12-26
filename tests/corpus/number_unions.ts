declare class Cell<T> {
  get(): T;
  set(v: T): void;
}
declare function cell<T>(v: T): Cell<T>;
declare function askLater(k: i64): Promise<i64>;

type Priority = 1 | 2 | 3;
type Rating = 1 | 2 | 3 | 4 | 5;
type Step = 0.5 | 1 | 1.5;
type Sign = -1 | 0 | 1;
type Head = { level: Priority; text: string };
interface Task {
  title: string;
  priority: Priority;
  rating: Rating | null;
  tag?: Sign;
}

const LEVELS: Priority[] = [1, 2, 3];
const SIZES = [10, 20, 30] as const;
type Size = (typeof SIZES)[number];

class Meter {
  level: Priority = 1;
  readonly max: 3 = 3;
  constructor(start: Priority) {
    this.level = start;
  }
  raise(by: Priority = 2): Priority {
    const next = this.level + by;
    if (next === 1 || next === 2 || next === 3) this.level = next;
    return this.level;
  }
}

function label(p: Priority): string {
  switch (p) {
    case 1:
      return "high";
    case 2:
      return "mid";
    case 3:
      return "low";
  }
}

function up(p: Priority): Priority {
  return p === 1 ? 1 : p === 2 ? 1 : 2;
}

function level(n: i64): Priority | null {
  if (n === 1 || n === 2 || n === 3) {
    return n;
  }
  return null;
}

function sign(n: i64): Sign {
  return n < 0 ? -1 : n > 0 ? 1 : 0;
}

export function labels(n: i64): string {
  const p = level(n);
  return p === null ? "none" : label(p) + label(up(p)) + `${p}` + String(p + 10);
}

export function tasks(n: i64): string {
  const all: Task[] = [
    { title: "a", priority: 3, rating: null },
    { title: "b", priority: 1, rating: 5, tag: -1 },
    { title: "c", priority: up(level(n) ?? 3), rating: 2, tag: sign(n) },
  ];
  all.sort((a, b) => a.priority - b.priority);
  let sum = 0;
  for (const t of all) {
    sum += t.priority * 10 + (t.rating ?? 0);
  }
  const first = all[0];
  if (first === null) return "";
  first.priority = 2;
  const p = first.priority;
  let q: Priority = p;
  q = 3;
  const shown = all.map((t) => `${t.title}${t.priority}${t.rating ?? 0}${t.tag ?? 9}`);
  return shown.join(",") + String(sum) + label(q);
}

export function steps(n: i64): string {
  let s: Step = 0.5;
  if (n > 2) {
    s = 1;
  } else if (n < 0) {
    s = 1.5;
  }
  const half: number = s / 2;
  const h: Head = { level: 2, text: "t" };
  const many = LEVELS.filter((x) => x > n).map((x) => x * 2);
  const size: Size = SIZES[1];
  return `${s} ${half} ${h.level + 1} ${many.length} ${size} ${LEVELS.includes(2)} ${LEVELS.indexOf(3)}`;
}

function pick<T>(xs: readonly T[], i: i64): T {
  const x = xs[i];
  if (x === null) throw new Error("none");
  return x;
}

export function generic(n: i64): string {
  const x = pick(LEVELS, 1);
  const p: Priority = x;
  const seen = new Set<Priority>();
  seen.add(p);
  seen.add(3);
  const by = new Map<Priority, string>([[1, "one"], [2, "two"]]);
  let out = "";
  for (const s of seen) {
    out += `${s}${by.get(s) ?? "-"}`;
  }
  return out + (by.has(1) ? "y" : "n") + String(n);
}

export function json(n: i64): string {
  const good = parseJson<Head>('{"level":2,"text":"x"}');
  const bad = parseJson<Head>('{"level":4,"text":"x"}');
  const s = parseJson<Step[]>("[0.5, 1, 1.5]");
  const steps: Step[] = s.ok ? s.value : [];
  const head: Head = { level: up(level(n) ?? 1), text: "t" };
  return `${good.ok ? good.value.level : 0} ${bad.ok} ${JSON.stringify(steps)} ${JSON.stringify(head)}`;
}

export function meters(n: i64): string {
  const m = new Meter(level(n) ?? 1);
  const a = m.raise();
  const b = m.raise(1);
  const { level: l, max } = m;
  const f = (p: Priority): Priority => (p === 3 ? 1 : p);
  const held = [a, b, l].map(f);
  const back: readonly Priority[] = held;
  const row: [Priority, string] = [f(a), "x"];
  const best = back.reduce((x, y) => (x > y ? x : y), a);
  const total = back.reduce((x, y) => x + y, 0);
  const spread = { ...m, level: f(b), text: "s" };
  const h: Head = spread;
  return `${a}${b}${l}${max}${held.join("-")}${row[0]}${best}${total}${h.level}${Math.max(a, b)}${a / 2}${a % 2}${-a}`;
}

export async function waits(n: i64): Promise<string> {
  const p: Priority = n > 1 ? 2 : 3;
  const got = await askLater(n);
  const q: Priority | null = level(got);
  return `${p}${q ?? 0}`;
}

export function crossed(n: i64): string {
  const held = cell<Priority>(level(n) ?? 3);
  held.set(up(held.get()));
  const heads = cell<Head[]>([{ level: held.get(), text: "a" }]);
  const steps = cell(new Map<Step, Priority | null>([[1.5, null], [0.5, level(n)]]));
  const all = [...steps.get()].map(([k, v]) => `${k}:${v ?? 0}`);
  return `${held.get()}${heads.get().map((h) => up(h.level)).join()}${all.join()}`;
}

export function choice(p: Priority, q: Priority | null): Step {
  return p === q ? 0.5 : p === 1 ? 1 : 1.5;
}
