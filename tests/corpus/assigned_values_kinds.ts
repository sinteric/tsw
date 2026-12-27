declare function loadNum(n: i64): Promise<i64>;
declare function getNum(n: i64): i64;
type Shape = { kind: "dot"; x: i64 } | { kind: "line"; len: number };
type Box<T> = { v: T | null; list: T[] };
interface Opt {
  n?: i64;
  s?: string;
  m: i64 | null;
  inner: { deep?: i64[] };
}
export async function waits(n: i64): Promise<string> {
  let a = 1;
  let b: i64;
  const xs = [1, 2, 3];
  const r = [
    (a = await loadNum(n)),
    a++,
    (b = a) + (await loadNum(b)),
    a,
    xs[(a = 1)] ?? 0,
    (xs[a] = await loadNum(a++)),
    a,
  ];
  let left: i64 | null = 3;
  let out = "";
  let got: i64;
  while ((got = await loadNum(left--)) !== 0 && left > -3) out += `${got},`;
  a += (a = 4) * (a = a + 1);
  return r.join(" ") + " " + xs.join(",") + out + `${a} ${left}`;
}
function* counted(n: i64): Generator<i64> {
  let i = 0;
  while (i < n % 7) yield i++;
}
export function gens(n: i64): string {
  let out = "";
  for (const x of counted(5)) out += `${x}`;
  return out;
}
function fill<T>(b: Box<T>, make: () => T): T {
  return (b.v ??= make());
}
function swap<T>(xs: T[], i: i64, x: T): T | null {
  let old: T | null = null;
  old = xs[i] ?? null;
  const y = (xs[i] = x);
  xs.push(y);
  return (old = old);
}
export function generic(n: i64): string {
  const b: Box<string> = { v: null, list: [] };
  let made = 0;
  const one = fill(b, () => `m${++made}`);
  const two = fill(b, () => `m${++made}`);
  const xs = [1, 2, 3];
  const s = swap(xs, 1, 9);
  return `${one} ${two} ${made} ${s ?? -1} ${xs.join(",")}`;
}
export function shapes(n: i64): string {
  let s: Shape = { kind: "dot", x: 1 };
  const t = (s = { kind: "line", len: 2.5 });
  const u = (s = n > 0 ? { kind: "dot", x: n } : { kind: "line", len: 0 });
  let m: string | i64 = 0;
  const word = (m = "ab");
  const len = word.length + m.length;
  const o: Opt = { m: null, inner: {} };
  const p = (o.n ??= 4) + (o.m ??= n % 100) + (o.inner.deep ??= [1, 2]).length;
  o.s ??= "x";
  const flag = (o.m = n > 5 ? null : 1) === null;
  return `${t.len} ${u.kind} ${len} ${p} ${o.s} ${flag} ${o.n++} ${--o.n} ${(o.n *= 2)}`;
}
export function shorts(n: i64): string {
  let i = 0;
  const a = i++ > 0 || i++ > 0;
  const b = i++ > 100 && i++ > 0;
  const c = n > 0 ? i++ : (i = 50);
  let s: string | null = null;
  const d = (s ??= "q") + s;
  const e = (s &&= "z") + (s ||= "k");
  const f = i > 2 ? ((s = i > 50 ? null : "w") ?? "none") : s;
  const g = [1, 2, 3].map((x) => (i += x));
  const h = [3, 1, 2].filter((x) => x > i-- - 57).length;
  return `${a} ${b} ${c} ${d} ${e} ${f} ${g.join(",")} ${h} ${i}`;
}
class Tree {
  left: Tree | null = null;
  count = 0;
  constructor(readonly v: i64) {}
  child(): Tree {
    return (this.left ??= new Tree(this.v + 1));
  }
  bump(): this {
    this.count++;
    return this;
  }
}
export function trees(n: i64): string {
  const t = new Tree(1);
  let at: Tree | null = t;
  t.child().child();
  let sum = 0;
  let next: Tree | null;
  do {
    sum += at.v;
  } while ((next = at.left) !== null && (at = next).v < 9);
  t.bump().bump().count--;
  return `${sum} ${t.count} ${t.left === null}`;
}
export function decs(n: i64): string {
  let d = decimal("1.5");
  const e = (d = d.add(decimal("2")));
  let f: number;
  const g = (f = n) / 2;
  const h = (f = 7);
  let u: u8 = 250;
  const w = u++ + ++u;
  return `${e} ${g} ${h / 2} ${w}`;
}
export function sw(n: i64): string {
  let k: i64;
  switch ((k = getNum(n) % 3)) {
    case 0:
      return `zero${k}`;
    case 1:
      return `one${k++}${k}`;
    default:
      return `more${k}`;
  }
}
export function late(n: i64): i64 {
  let x: i64;
  if ((x = n % 10) > 3 && (x = x * 2) > 10) return x;
  return x--;
}
function either<T>(first: boolean, a: T, b: T): T {
  return first ? a : b;
}
export function chosen(n: i64): string {
  let x: i64 | null = null;
  const a = (x = either(n > 1, 100, n)) + x;
  let y: i64 | null = n > 1 ? null : 2;
  const b = (y ??= either(n > 5, n, 7)) + y;
  const z: i64 | null = either(n > 1, 1, null);
  return `${a} ${b} ${z === null}`;
}
