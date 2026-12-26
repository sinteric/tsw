type Named = { name: string };
type Row = { id: i64; name: string; tags: string[] };
type Shape = { kind: "dot"; n: i64 } | { kind: "line"; text: string };

function nameOf<T extends Named>(x: T): string {
  return x.name;
}

function longest<T extends { length: i64 }>(a: T, b: T): T {
  return a.length < b.length ? b : a;
}

function get<T, K extends keyof T>(x: T, k: K): T[K] {
  return x[k];
}

function put<T, K extends keyof T>(x: T, k: K, v: T[K]): void {
  x[k] = v;
}

function column<T, K extends keyof T>(xs: T[], k: K): T[K][] {
  return xs.map((x) => x[k]);
}

function renamed<T extends Named>(x: T, name: string): T {
  return { ...x, name };
}

function changed<T extends { id: i64 }>(xs: T[], id: i64, patch: Partial<T>): T[] {
  return xs.map((x) => (x.id === id ? { ...x, ...patch } : x));
}

function count<K extends string>(m: Record<K, i64>, keys: K[]): i64 {
  let n = 0;
  for (const k of keys) {
    n += m[k];
  }
  return n;
}

function groups<T, K extends string>(xs: T[], key: (x: T) => K): Map<K, T[]> {
  const out = new Map<K, T[]>();
  for (const x of xs) {
    const k = key(x);
    const own = out.get(k);
    if (own) {
      own.push(x);
    } else {
      out.set(k, [x]);
    }
  }
  return out;
}

function sorted<T, K extends string | number>(xs: readonly T[], key: (x: T) => K): T[] {
  return [...xs].sort((a, b) => {
    const x = key(a);
    const y = key(b);
    return x < y ? -1 : x > y ? 1 : 0;
  });
}

function told<T>(x: T): string {
  if (typeof x === "string") {
    return `text ${x.toUpperCase()}`;
  }
  if (typeof x === "number") {
    return "number";
  }
  if (x instanceof Error) {
    return `error ${x.message}`;
  }
  if (x === null) {
    return "nothing";
  }
  return Array.isArray(x) ? "list" : "other";
}

function size<T extends Shape>(x: T): i64 {
  switch (x.kind) {
    case "dot":
      return x.n;
    case "line":
      return x.text.length;
  }
}

function first<T extends Shape>(x: T): i64 {
  if (x.kind === "dot") {
    return x.n;
  }
  return x.text.length * 100;
}

function side<T extends Shape>(x: T): i64 {
  const n = x.kind === "line" ? x.text.length : 0;
  return x.kind === "dot" && x.n > 1 ? x.n + n : n;
}

function shown<T extends string | number>(x: T): string {
  return typeof x === "string" ? x.trim() : `${x}!`;
}

function listed<T>(x: T | T[]): T[] {
  return Array.isArray(x) ? x : [x];
}

function clamp<T extends number>(x: T, lo: T, hi: T): T {
  return x < lo ? lo : x > hi ? hi : x;
}

interface Linked<T extends Linked<T>> {
  next: T | null;
}
type Leaf = { next: Leaf | null; v: i64 };

function last<T extends Linked<T>>(x: T): T {
  let at = x;
  while (at.next !== null) {
    at = at.next;
  }
  return at;
}

class Repo<T extends { id: i64 }, M = string> {
  private items: Map<i64, T> = new Map<i64, T>();
  note: M | null = null;

  add(x: T): void {
    this.items.set(x.id, x);
  }

  find(id: i64): T | null {
    return this.items.get(id) ?? null;
  }

  get size(): i64 {
    return this.items.size;
  }
}

type Box<T = i64, L = T[]> = { it: T; all: L };

function empty<T = string>(xs: T[] = []): i64 {
  return xs.length;
}

function row(id: i64): Row {
  return { id, name: `row ${id}`, tags: ["a"] };
}

export function names(id: i64): string {
  const r = row(id);
  const again = renamed(r, "new");
  return `${nameOf(r)} ${nameOf({ name: "x", age: 2 })} ${again.name} ${again.id} ${r.name}`;
}

export function longer(n: i64): string {
  return longest("ab", "a".repeat(n)) + longest([1], [1, n]).join();
}

export function keys(n: i64): string {
  const r = row(n);
  put(r, "id", n * 2);
  put(r, "tags", ["b", "c"]);
  const ids = column([r, row(3)], "id");
  return `${get(r, "id") + 1} ${get(r, "name")} ${get(r, "tags").join()} ${ids.join()}`;
}

export function patched(n: i64): string {
  const rows = changed([row(1), row(2)], n, { name: "changed" });
  return rows.map((r) => `${r.id}${r.name}`).join();
}

export function counted(n: i64): i64 {
  return count({ a: n, b: 2 }, ["a", "b", "a"]);
}

export function grouped(n: i64): string {
  const all = groups([1, 2, 3, n], (x) => (x % 2 === 0 ? "even" : "odd"));
  return `${all.get("even")?.join() ?? "-"} ${all.get("odd")?.join() ?? "-"}`;
}

export function ordered(n: i64): string {
  const rows = [row(n), row(3), row(1)];
  const a = sorted(rows, (r) => r.id);
  const b = sorted(rows, (r) => r.name);
  return a.map((r) => `${r.id}`).join() + b.map((r) => r.name).join();
}

export function kinds(n: i64): string {
  const all = [told("ab"), told(n), told(new Error("bad")), told(true), told([n])];
  return `${all.join()} ${told<Row | null>(n > 0 ? row(n) : null)}`;
}

export function sizes(n: i64): i64 {
  const line: Shape = n > 1 ? { kind: "line", text: "abc" } : { kind: "dot", n };
  const own = size({ kind: "dot", n }) * 1000 + size({ kind: "line", text: "abcd" });
  return own + first(line) + first({ kind: "line", text: "ab" }) + side({ kind: "dot", n }) + side(line);
}

export function texts(n: i64): string {
  return shown(" a ") + shown(n) + shown(1.5) + listed<i64>(n).join() + listed<i64>([n, 2]).join();
}

export function clamped(n: i64): i64 {
  return clamp(n, 0, 10) + clamp(3, 1, 2);
}

export function chain(n: i64): i64 {
  const a: Leaf = { next: null, v: n };
  const b: Leaf = { next: { next: a, v: 1 }, v: 0 };
  return last(b).v;
}

export function stored(n: i64): string {
  const all = new Repo<Row>();
  all.add(row(n));
  all.add(row(n));
  all.note = "kept";
  return `${all.size} ${all.find(n)?.name ?? "-"} ${all.find(n + 1)?.name ?? "-"} ${all.note}`;
}

export function boxed(n: i64): i64 {
  const a: Box = { it: n, all: [n, 1] };
  const b: Box<string, i64> = { it: "abc", all: n };
  return a.it + a.all.length + b.it.length + b.all + empty() + empty([1, 2]);
}
