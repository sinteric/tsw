type Status = "open" | "done" | "late";
type Task = { id: i64; status: Status; owner: string | null; tags: string[] };
type Shape = { type: "circle"; r: f64 } | { type: "rect"; w: f64; h: f64 } | { type: "none" };
interface HasId { readonly id: i64 }
interface Dated extends HasId { at: i64 }
interface Event2 extends Dated, Titled { kind: "event"; place: string | null }
interface Titled { title: string }
interface Note extends Titled { kind: "note"; body: string }
type Item = Event2 | Note;
type MaybeItem = Item | null;
type Deep = { a: { b: { c: i64 }; tag: "x" | "y" }; list: { n: i64; s: Status }[] };
type Decision = { allowed: true; reason: string; limit: i64 } | { allowed: false; reason: string };
type List = { v: i64; next: List } | null;
class Acc {
  total: i64;
  name: string;
  constructor(total: i64, name: string) { this.total = total; this.name = name; }
  add(n: i64): void { this.total += n; }
}
function area(s: Shape): f64 {
  switch (s.type) {
    case "circle": return 3 * s.r * s.r;
    case "rect": return s.w * s.h;
    case "none": return 0;
  }
}
function sum(xs: readonly { readonly n: i64 }[]): i64 {
  let t: i64 = 0;
  for (const x of xs) t += x.n;
  return t;
}
function idOf(x: HasId): i64 { return x.id; }
function named(x: { title: string }): string { return x.title; }
function total(a: { total: i64 }): i64 { a.total += 1; return a.total; }
function decide(n: i64): Decision {
  return n > 10 ? { allowed: false, reason: "too big" } : { allowed: true, reason: "ok", limit: 10 - n };
}
function reason(d: Decision): string { return d.reason; }
function pick(i: MaybeItem): string {
  if (i === null) return "none";
  if (i.kind === "event") return `${i.title}@${i.place ?? "-"} ${i.at}`;
  return i.title + i.body;
}
function llen(l: List): i64 { let n: i64 = 0; let c = l; while (c !== null) { n += c.v; c = c.next; } return n; }
function nextStatus(t: Task): Task {
  const status: Status = t.status === "open" ? "done" : "late";
  return { ...t, status };
}
export function f(k: i64): string {
  const t: Task = { id: k, status: "open", owner: null, tags: ["a"] };
  const t2 = nextStatus(t);
  const t3 = { ...t2, owner: "kim" };
  const t4: Task = { ...t3, status: "late", tags: [...t3.tags, "b"] };
  const e: Event2 = { id: k, at: k + 1, title: "meet", kind: "event", place: null };
  const n: Note = { kind: "note", title: "n", body: "!" };
  const items: Item[] = [e, n, { ...e, place: "room" }];
  const out: string[] = items.map((i) => pick(i));
  const rows = [{ n: k, s: "x" }, { n: k + 1, s: "y" }];
  const acc = new Acc(k, "acc");
  const v = total(acc);
  const d: Deep = { a: { b: { c: k }, tag: "x" }, list: [{ n: 1, s: "open" }] };
  d.a.b.c += 1;
  d.list.push({ n: 5, s: "late" });
  const l: List = { v: k, next: { v: 2, next: null } };
  const shapes: Shape[] = [{ type: "circle", r: 2 }, { type: "rect", w: 2, h: 3 }, { type: "none" }];
  let sq: f64 = 0;
  for (const s of shapes) sq += area(s);
  return `${t2.status} ${t3.owner} ${t4.tags.join("")} ${t4.status} ${out.join(",")} ${sum(rows)} ${sum(d.list)} ${v} ${acc.total} ${idOf(e)} ${named(e)} ${named(n)} ${reason(decide(k))} ${d.a.b.c} ${llen(l)} ${sq} ${items.map((i) => i.title).join("")} ${items.length}`;
}
export function g(k: i64): string {
  const { id, ...rest } = { id: k, a: "x", b: k * 2 };
  const { a, ...more } = rest;
  let big = { ...more, c: true };
  if (k > 3) big = { b: 1, c: false };
  const d = decide(k);
  if (d.allowed) return `${id}${a}${more.b}${big.b}${big.c} ${d.limit}`;
  const ok = d.allowed;
  return `${id}${a}${more.b}${big.b}${big.c} ${d.reason} ${ok}`;
}
export function h(k: i64): string {
  let s: Shape = { type: "circle", r: 1.5 };
  const before = s.type;
  if (k > 2) s = { type: "rect", w: 1, h: 2.5 };
  const kind = s.type;
  const known = kind === "rect";
  if (s.type !== "circle") return `${before} ${kind} ${known} rest`;
  return `${before} ${kind} ${known} ${s.r}`;
}
