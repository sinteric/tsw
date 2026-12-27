type Row = { id: i64; name: string };
type Node = { value: i64; kids: Node[] };
type Tree<T> = { value: T; kids: Tree<T>[] };
interface Page<T> { items: T[]; next: string | null; tags?: string[] }
type Shown<T> = { kind: "list"; items: T[]; more: T[] } | { kind: "one"; item: T; extra: T | null };
function by<T>(k: (x: T) => i64): (a: T, b: T) => i64 {
  return (a, b) => k(a) - k(b);
}
function down<T>(f: (a: T, b: T) => i64): (a: T, b: T) => i64 {
  return (a, b) => f(b, a);
}
function depth<T>(t: Tree<T>): i64 {
  let most = 0;
  for (const k of t.kids) most = Math.max(most, depth(k));
  return most + 1;
}
function sum<T>(t: Tree<T>, f: (x: T) => i64): i64 {
  return t.kids.reduce((a, k) => a + sum(k, f), f(t.value));
}
function count<T>(p: Page<T>): i64 {
  return p.items.length + (p.next === null ? 0 : 100) + (p.tags?.length ?? 0) * 10;
}
function shown<T>(s: Shown<T>): i64 {
  return s.kind === "list" ? s.items.length + s.more.length : s.extra === null ? 1 : 2;
}
function last<T>(o: { list: T[]; spare: T | null }): T | null {
  return o.list.at(-1) ?? o.spare;
}
const plus = (a: i64) => (b: i64) => a + b;
export function sorted(n: i64): string {
  const rows: Row[] = [{ id: n, name: "a" }, { id: 3, name: "b" }, { id: 1, name: "c" }];
  rows.sort(by((r) => r.id));
  const back = rows.toSorted(down(by((r) => r.id)));
  return rows.map((r) => r.name).join("") + back.map((r) => r.name).join("") + [1, n].map(plus(2)).join(",");
}
export function trees(n: i64): i64 {
  return depth({ value: 4, kids: [] }) + 10 * depth({ value: n, kids: [{ value: 2, kids: [] }] })
    + 100 * sum({ value: n, kids: [{ value: 2, kids: [] }, { value: 3, kids: [{ value: 9, kids: [] }] }] }, (x) => x);
}
export function pages(n: i64): string {
  const a = count({ items: [n], next: null });
  const b = count({ items: ["x", "y"], next: "p", tags: [] });
  const c = shown({ kind: "list", items: [n], more: [] });
  const d = shown({ kind: "one", item: n, extra: null });
  const e = last({ list: [n], spare: null });
  return `${a} ${b} ${c} ${d} ${e ?? -1}`;
}
export function lists(n: i64): string {
  const xs = [{ id: n, tags: [] }, { id: 2, tags: ["a"] }];
  xs[0]!.tags.push("z");
  const ys = [1, 2, n].reduce((a: i64[], x) => [...a, x * 2], []);
  const zs = [1, 2, n].reduce((a: i64 | null, x) => (a === null || x > a ? x : a), null);
  return xs.map((x) => x.tags.join("+")).join() + ys.join() + `${zs ?? 0}`;
}
export function counted(n: i64): i64 {
  const all = [n, 1, 2].reduce((acc: { odd: i64[]; even: i64[] }, x) => {
    (x % 2 === 0 ? acc.even : acc.odd).push(x);
    return acc;
  }, { odd: [], even: [] });
  return all.odd.length * 10 + all.even.length;
}
type Kids<T> = { value: T; kids: Kids<T>[] };
function val<T>(t: Kids<T>): T {
  return t.value;
}
function run<T>(o: { f: () => T; none: T[] }): T {
  return o.f();
}
function many<T>(o: { xs: ((n: i64) => T)[]; none: string | null }): T {
  return o.xs[0]!(3);
}
export function mixed(n: i64): number {
  return first({ items: [1, 2.5, n], next: null }) + first({ items: [n, 2.5], next: null });
}
function first<T>(p: Page<T>): T {
  return p.items[0]!;
}
export function kinds(n: i64): string {
  const s: string | null = n > 2 ? "q" : null;
  const r: "a" | "b" = val({ value: "a", kids: [] });
  const o = val({ value: { id: n, name: "x" }, kids: [] });
  const f = val({ value: { f: (x: i64) => x + n }, kids: [] });
  return `${val({ value: s, kids: [] }) ?? "none"} ${r} ${o.name}${o.id} ${f.f(2)}`;
}
export function changed(n: i64): i64 {
  let c = 0;
  const r = val({ value: (c = n), kids: [] });
  return r + c;
}
export function beside(n: i64): string {
  const xs = [
    { id: n, tags: [], r: { q: [] } },
    { id: 2, tags: ["a"], r: { q: [1.5] } },
  ];
  return xs.map((x) => x.tags.length + x.r.q.length).join();
}
