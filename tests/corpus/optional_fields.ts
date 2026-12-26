type Note = { text: string; pinned?: boolean };
type Todo = { title: string; due?: string; hours?: f64; note?: Note; count?: i64 };
type Patch = { title?: string; due?: string; hours?: f64; count?: i64 };
interface Opts { limit?: i64; readonly name?: string; tag?: "a" | "b" }
class Box {
  label?: string;
  size?: i64 = 3;
  constructor(label?: string) { if (label != null) { this.label = label; } }
  grow(by?: i64): i64 { this.size = (this.size ?? 0) + (by ?? 1); return this.size; }
}
function make(n: i64): Todo {
  if (n === 0) { return { title: "a" }; }
  if (n === 1) { return { title: "b", due: "mon", note: { text: "x" } }; }
  return { title: "c", hours: 2, count: n, note: { text: "yy", pinned: true } };
}
function patched(t: Todo, p: Patch): Todo { return { ...t, ...p }; }
function show(t: Readonly<Todo>): string {
  return `${t.title}|${t.due ?? "-"}|${t.hours ?? -1}|${t.count ?? -2}|${t.note?.text ?? "~"}|${t.note?.pinned ?? false}`;
}
export function shows(n: i64): string { return show(make(n)); }
export function patches(n: i64): string {
  const p: Patch = n % 2 === 0 ? { due: "fri", hours: 1.5 } : { count: n };
  return show(patched(make(n), p)) + show(patched(make(n + 1), {}));
}
function opts({ limit = 10, name = "nobody", tag }: Opts): string { return `${limit} ${name} ${tag ?? "none"}`; }
export function defaults(n: i64): string {
  return opts({}) + opts({ limit: n }) + opts({ name: "z", tag: "b" });
}
export function boxes(n: i64): string {
  const b = n > 1 ? new Box() : new Box("l" );
  const a = b.grow();
  const c = b.grow(n);
  return `${b.label ?? "no"} ${a} ${c} ${b.size ?? -1}`;
}
function last(a: i64, b?: i64, c?: string): string { return `${a}${b ?? -7}${c ?? "y"}`; }
export function args(n: i64): string {
  const local = (k: i64, more?: i64): i64 => more != null ? k + more : k;
  const u = { ...make(n), extra: n };
  return last(n) + last(n, 2) + last(n, n, "q") + `${local(n)} ${local(n, 5)} ${u.extra} ${u.due ?? "?"}`;
}
export function narrow(n: i64): i64 {
  const t = make(n);
  if (t.count != null) { return t.count; }
  if (t.due != null && t.due === "mon") { return t.due.length; }
  t.due = "later";
  const { due = "never", hours, ...rest } = t;
  return due.length + (hours == null ? 100 : 200) + rest.title.length;
}
function pick<T>(xs: T[], at?: i64): T | null { return xs[at ?? 0]; }
type Held<T> = { it?: T };
function held<T>(it?: T): Held<T> { return it == null ? {} : { it }; }
export function generic(n: i64): i64 {
  const h: Held<i64> = held(n);
  return (pick([n, 2]) ?? 0) + (pick([n, 2], 1) ?? 0) + (h.it ?? 1000);
}
const BASE: Todo = { title: "base", hours: 3 };
const MADE = { ...BASE, due: "x" };
export function fixed(n: i64): string { return show(BASE) + show(MADE) + `${n}`; }
export function same(n: i64): boolean { return make(n).due === make(1).due; }
