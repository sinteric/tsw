declare class Cell<T> {
  get(): T;
  set(v: T): void;
}
declare function cell<T>(v: T): Cell<T>;

type Value = string | i64 | boolean;
type Size = "small" | "large";
type Point = { x: i64; y: number };
type Wide = Size | number | boolean | i64[] | Point | Map<string, Value> | Set<i64> | Temporal.PlainDate;
type Shape = { kind: "dot"; at: Point } | { kind: "none" };

function shown(v: Value): string {
  return typeof v === "string" ? `"${v}"` : typeof v === "boolean" ? (v ? "yes" : "no") : `${v + 1}`;
}

function wide(w: Wide): string {
  if (typeof w === "string") return w === "small" ? "S" : "L";
  if (typeof w === "number") return `${w * 2}`;
  if (typeof w === "boolean") return `${!w}`;
  if (Array.isArray(w)) return `[${w.join()}]`;
  if (w instanceof Map) return [...w].map(([k, v]) => k + shown(v)).join("&");
  if (w instanceof Set) return `{${[...w].join()}}`;
  if (w instanceof Temporal.PlainDate) return w.add({ days: 1 }).toString();
  return `(${w.x},${w.y})`;
}

export function one(n: i64): string {
  const v: Value = n % 3 === 0 ? n : n % 3 === 1 ? `t${n}` : n > 5;
  const c = cell<Value>(v);
  const first = shown(c.get());
  c.set(n);
  c.set(shown(c.get()));
  return `${first} ${shown(c.get())}`;
}

export function rows(n: i64): string {
  const row: Value[] = [n, `k${n}`, n % 2 === 0];
  const table = [row, [...row, "end"], []];
  const got = cell(table).get();
  row.push("later");
  got[0]!.push(false);
  return got.map((r) => r.map(shown).join("|")).join("/");
}

export function missing(n: i64): string {
  const all: (Value | null)[] = [null, n, null, "x"];
  const got = cell(all).get();
  const alone = cell<Value | null>(n % 2 === 0 ? null : n > 7).get();
  return `${got.map((v) => (v === null ? "-" : shown(v))).join("")} ${alone === null ? "none" : shown(alone)}`;
}

export function every(n: i64, x: number): string {
  const all: Wide[] = [
    "small",
    "large",
    x,
    n > 3,
    [n, n * 2],
    new Map<string, Value>([["a", n], ["b", "c"], ["d", true]]),
    new Set([n, 4, n]),
    Temporal.PlainDate.from({ year: 2024, month: 2, day: 28 }),
    { x: n, y: x },
  ];
  const got = cell(all).get();
  return got.map((w) => wide(w)).join(" ");
}

export function inside(n: i64): string {
  const r: { id: Value; more?: Value; by: Record<string, Value>; pair: [Value, Value | null] } = {
    id: n,
    by: { a: "x", b: n, c: false },
    pair: [n > 2, null],
  };
  const got = cell(r).get();
  got.by["d"] = "new";
  got.more = got.pair[0];
  const texts = Object.entries(got.by).map(([k, v]) => `${k}${shown(v)}`);
  const last = got.pair[1];
  return `${shown(got.id)} ${shown(got.more)} ${texts.join()} ${last === null ? "null" : shown(last)} ${Object.keys(r.by).length}`;
}

export function objects(n: i64): string {
  const all: (string | Shape)[] = ["a", { kind: "dot", at: { x: n, y: 0.5 } }, { kind: "none" }];
  const got = cell(all).get();
  return got
    .map((s) => (typeof s === "string" ? s : s.kind === "dot" ? `${s.at.x + 1}:${s.at.y}` : s.kind))
    .join(" ");
}

export function calls(n: i64): string {
  const made: (string | ((x: i64) => i64))[] = ["plain", (x) => x * n];
  return made.map((f) => (typeof f === "function" ? `${f(3)}` : f)).join();
}
