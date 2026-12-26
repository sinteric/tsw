type State = "todo" | "doing" | "done";
type Counts = Record<string, i64>;
type Scores = { [name: string]: number };

interface Task {
  title: string;
  state: State;
  hours: i64;
}

const LABELS: Record<State, string> = { todo: "To do", done: "Done", doing: "In progress" };
const ORDER: Record<State, i64> = { doing: 0, todo: 1, done: 2 };
const LATE = { ...LABELS, done: "Closed" };
const LIMITS: Partial<Record<State, i64>> = { doing: 3 };
const WORDS: Counts = { one: 1, "12": 12, two: 2, "3": 3, "03": 30, "two words": 22 };
const MORE: Counts = { ...WORDS, one: 100, ["add" + "ed"]: 7, "1": 1 };
const NESTED: Record<string, Record<State, i64[]>> = {
  a: { todo: [1, 2], doing: [], done: [3] },
  b: { done: [4], todo: [], doing: [5, 6] },
};
const MANY: Counts = { a: 1, b: 2, c: 3, d: 4, e: 5, f: 6, g: 7, h: 8, i: 9, j: 10, k: 11, l: 12 };
const TODO = LABELS.todo;

function states(): State[] {
  return ["todo", "doing", "done"];
}

function pick(n: i64): State {
  const all = states();
  return all[n % 3] ?? "todo";
}

function shown(r: Readonly<Counts>): string {
  return Object.entries(r)
    .map(([k, v]) => `${k}=${v}`)
    .join(" ");
}

function tasks(n: i64): Task[] {
  const out: Task[] = [];
  for (let i = 0; i < n; i++) {
    out.push({ title: `t${i % 5}`, state: pick(i * 2), hours: i });
  }
  return out;
}

export function constants(n: i64): string {
  const s = pick(n);
  const word = ["one", "12", "03", "none", "k"][n % 5] ?? "";
  return [
    LABELS[s],
    LATE[s],
    TODO,
    `${ORDER[s]}`,
    `${LIMITS[s] ?? -1}`,
    `${WORDS[word] ?? -1}`,
    `${MANY[word] ?? -1}`,
    shown(WORDS),
    shown(MORE),
    Object.keys(LABELS).join(),
    Object.keys(LIMITS).join(),
  ].join("|");
}

export function nested(n: i64): i64 {
  const row = NESTED[n % 2 === 0 ? "a" : "b"];
  if (row === null) {
    return -1;
  }
  return row[pick(n)].reduce((a, b) => a * 10 + b, 0) + (NESTED.c === null ? 1000 : 0);
}

export function counted(n: i64): string {
  const counts: Counts = {};
  for (const t of tasks(n)) {
    counts[t.title] = (counts[t.title] ?? 0) + t.hours;
  }
  delete counts.t1;
  counts["7"] = 7;
  counts.t9 = n;
  counts.t9 ??= 5;
  counts.t8 ??= 6;
  delete counts["t3"];
  counts["t3"] = 33;
  return shown(counts);
}

export function whole(n: i64): string {
  const by: Record<State, i64> = { todo: 0, doing: 0, done: 0 };
  for (const t of tasks(n)) {
    by[t.state] += t.hours;
  }
  by.todo++;
  by["done"] -= 1;
  by[pick(n)] *= 2;
  const total = Object.values(by).reduce((a, b) => a + b, 0);
  return `${Object.entries(by)
    .map(([s, h]) => `${LABELS[s]}:${h}`)
    .join()} ${total}`;
}

export function copies(n: i64): string {
  const one: Counts = { a: n, b: 2 };
  const two = { ...one, c: 3, [`k${n}`]: 4, a: 5 };
  const three: Counts = { z: 0, ...two, ...one };
  one.a = 99;
  delete two.b;
  return `${shown(one)} / ${shown(two)} / ${shown(three)}`;
}

export function keyed_copies(n: i64): string {
  const base: Record<State, i64> = { done: 1, todo: 2, doing: 3 };
  const some: Partial<Record<State, i64>> = {};
  some[pick(n)] = 10;
  const mixed = { ...base, ...some, [pick(n + 1)]: 20 };
  const again: Record<State, i64> = { ...mixed, ...base, todo: n };
  const back: Partial<Record<State, i64>> = { ...some, ...base };
  delete back.done;
  base.done = 50;
  const text = (r: Record<State, i64>): string =>
    Object.entries(r)
      .map(([k, v]) => `${k}${v}`)
      .join();
  return `${text(mixed)} ${text(again)} ${Object.keys(back).join()} ${back.todo ?? 0}`;
}

export function grouped(n: i64): string {
  const by = Object.groupBy(tasks(n), (t) => t.state);
  const names = Object.groupBy(tasks(n), (t) => t.title);
  const late = by.done?.length ?? -1;
  return `${states()
    .map((s) => by[s]?.length ?? 0)
    .join()} ${late} ${Object.entries(names)
    .map(([k, list]) => `${k}:${list.length}`)
    .join()}`;
}

export function from_entries(n: i64): string {
  const hours = Object.fromEntries(tasks(n).map((t) => [t.title, t.hours]));
  const doubled = Object.fromEntries(Object.entries(hours).map(([k, v]) => [k, v * 2]));
  const by = Object.fromEntries(states().map((s, i) => [s, i]));
  return `${shown(hours)} ${shown(doubled)} ${by.done ?? -1} ${Object.hasOwn(hours, "t3")}`;
}

export function own_names(n: i64): string {
  const r: Counts = { constructor: n, length: 2, keys: 3 };
  const has = ["constructor", "toString", "length", "size"].map((k) => Object.hasOwn(r, k));
  return `${has.join()} ${r["valueOf"] ?? -2} ${r.constructor ?? 0}`;
}

export function narrowed(n: i64): i64 {
  const r: Counts = { a: n };
  if (n > 2) {
    r.b = n * 2;
  }
  const b = r.b;
  const k = "b";
  const more = r[k] !== null ? r[k] + 1 : 0;
  return (b === null ? -1 : b) + more + (r.b !== null && r.b > 8 ? 100 : 0);
}

export function shared(n: i64): i64 {
  const lists: Record<string, i64[]> = {};
  for (let i = 0; i < n; i++) {
    const k = `${i % 3}`;
    const list = lists[k] ?? [];
    list.push(i);
    lists[k] = list;
  }
  const { a, b } = { a: lists["0"], b: lists["1"] };
  return (a?.length ?? 0) * 100 + (b?.length ?? 0) * 10 + (lists["2"]?.length ?? 0);
}

export function decimals(n: i64): string {
  const scores: Scores = { x: n / 4 };
  scores.y = 0.5;
  scores["z"] = n;
  const { x, y } = Object.fromEntries(Object.entries(scores));
  return `${x ?? 0} ${y ?? 0} ${Object.values(scores).reduce((a, b) => a + b, 0)}`;
}

function sizes<V>(r: Record<string, V>): i64 {
  return Object.keys(r).length;
}

function first<V>(r: Record<string, V>, or: V): V {
  return Object.values(r)[0] ?? or;
}

export function generic(n: i64): string {
  const flags: Record<string, boolean> = { on: n % 2 === 0 };
  const names: Record<string, State> = n > 3 ? { a: pick(n) } : {};
  return `${sizes(flags)}${sizes(names)}${first(names, "done")}`;
}

function changed(r: Counts, k: string): void {
  r[k] = (r[k] ?? 10) - 1;
}

export function passed(n: i64): string {
  const r: Counts = {};
  for (let i = 0; i < n % 40; i++) {
    changed(r, `k${i * i % 17}`);
  }
  return shown(r);
}

type Marks = {
  [name :
    string]: true;
};

function kept<T>(x: T): T {
  const xs = [x];
  xs.push(x);
  return xs[1] ?? x;
}

export function marked(n: i64): string {
  const seen: Marks = { start: true };
  seen[`k${n % 3}`] = true;
  const both: Record<State, true> = { todo: true, done: true, doing: true };
  const some: Partial<Record<State, true>> = { todo: true };
  if (n > 2) some.done = kept<true>(true);
  const by = new Map<string, true>([["a", true]]);
  for (const k of Object.keys(seen)) by.set(k, true);
  return `${Object.keys(seen).join()} ${both.doing} ${some.done ?? false} ${by.size}`;
}
