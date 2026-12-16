declare function loadNum(k: i64): Promise<i64>;
declare function later(f: () => i64): void;
declare function laterText(f: () => string): void;

type Box<T> = { v: T };

type Pair<A, B> = { a: A; b: B };

interface Page<T> {
  items: T[];
  next: Box<i64> | null;
}

type Tree<T> = { v: T; kids: Tree<T>[] };

type List<T> = T[];

type Outcome<T> = { kind: "ok"; value: T } | { kind: "err"; msg: string };

type Shape = { kind: "dot" } | { kind: "line"; len: i64 };

class Stack<T> {
  items: T[] = [];
  count: i64 = 0;

  push(x: T): void {
    this.items.push(x);
    this.count += 1;
  }

  pop(): T | null {
    if (this.count === 0) {
      return null;
    }
    this.count -= 1;
    return this.items[this.count];
  }

  peek(): T | null {
    return this.items[this.count - 1];
  }

  size(): i64 {
    return this.count;
  }

  copy(): Stack<T> {
    const s = new Stack<T>();
    for (let i = 0; i < this.count; i++) {
      const x = this.items[i];
      if (x !== null) {
        s.push(x);
      }
    }
    return s;
  }
}

class Node<T> {
  v: T;
  next: Node<T> | null;

  constructor(v: T, next: Node<T> | null) {
    this.v = v;
    this.next = next;
  }
}

class Queue<T> {
  items: T[] = [];

  async fill(x: T, k: i64): Promise<i64> {
    const n = await loadNum(k);
    for (let i = 0; i < n % 4; i++) {
      this.items.push(x);
    }
    return this.items.length;
  }
}

class Shelf {
  names: Stack<string> = new Stack<string>();
  sizes: Stack<i64> = new Stack<i64>();
  last: Box<f64> = { v: 0.0 };

  put(name: string, size: i64): void {
    this.names.push(name);
    this.sizes.push(size);
    this.last = wrap(toF64(size) / 2.0);
  }
}

function wrap<T>(x: T): Box<T> {
  return { v: x };
}

function unwrap<T>(b: Box<T>): T {
  return b.v;
}

function first<T>(xs: readonly T[]): T | null {
  return xs[0];
}

function last<T>(xs: T[]): T | null {
  return xs[xs.length - 1];
}

function pairOf<A, B>(a: A, b: B): Pair<A, B> {
  return { a: a, b: b };
}

function swap<A, B>(p: Pair<A, B>): Pair<B, A> {
  return { a: p.b, b: p.a };
}

function boxAll<T>(xs: T[]): Box<T>[] {
  return xs.map((x): Box<T> => {
    return { v: x };
  });
}

function zip<A, B>(xs: A[], ys: B[]): Pair<A, B>[] {
  const out: Pair<A, B>[] = [];
  for (let i = 0; i < xs.length && i < ys.length; i++) {
    const x = xs[i];
    const y = ys[i];
    if (x !== null && y !== null) {
      out.push(pairOf(x, y));
    }
  }
  return out;
}

function repeat<T>(x: T, n: i64): T[] {
  const out: T[] = [];
  for (let i = 0; i < n; i++) {
    out.push(x);
  }
  return out;
}

function count<T>(xs: List<T>): i64 {
  return xs.length;
}

function twice<T>(x: T): Box<Box<T>> {
  return wrap<Box<T>>(wrap<T>(x));
}

function depth<T>(x: T, n: i64): i64 {
  if (n <= 0) {
    return 0;
  }
  return 1 + depth<T>(x, n - 1);
}

function leaf<T>(v: T): Tree<T> {
  return { v: v, kids: [] };
}

function size<T>(t: Tree<T>): i64 {
  let n = 1;
  for (let i = 0; i < t.kids.length; i++) {
    const k = t.kids[i];
    if (k !== null) {
      n += size(k);
    }
  }
  return n;
}

function okOr<T>(r: Outcome<T>, fallback: T): T {
  switch (r.kind) {
    case "ok":
      return r.value;
    case "err":
      return fallback;
  }
}

function parse(n: i64): Outcome<i64> {
  if (n < 0) {
    return { kind: "err", msg: "negative" };
  }
  return { kind: "ok", value: n * 3 };
}

function chain<T>(xs: T[]): Node<T> | null {
  let head: Node<T> | null = null;
  for (let i = xs.length - 1; i >= 0; i--) {
    const x = xs[i];
    if (x !== null) {
      head = new Node(x, head);
    }
  }
  return head;
}

function chainLength<T>(n: Node<T> | null): i64 {
  if (n === null) {
    return 0;
  }
  return 1 + chainLength(n.next);
}

async function boxedLoad<T>(tag: T, k: i64): Promise<Pair<T, i64>> {
  const n = await loadNum(k);
  return pairOf(tag, n);
}

export function boxes(n: i64): i64 {
  const b: Box<i64> = { v: n };
  const s = wrap("x");
  const bb: Box<Box<i64>> = { v: { v: n + 1 } };
  const strs: Box<string>[] = [wrap("a"), { v: "bc" }, s];
  let len = 0;
  for (let i = 0; i < strs.length; i++) {
    const x = strs[i];
    if (x !== null) {
      len += x.v.length;
    }
  }
  return b.v + unwrap(bb.v) + unwrap<i64>(b) + len;
}

export function pairs(n: i64): f64 {
  const p = pairOf(n, 2.5);
  const q = swap(p);
  const r = pairOf<string, boolean>("k", n > 3);
  return q.a * toF64(q.b) + (r.b ? 1.0 : 0.0) + toF64(r.a.length);
}

export function pages(n: i64): i64 {
  const p: Page<string> = { items: repeat("ab", n), next: wrap(n) };
  const q: Page<Pair<i64, string>> = { items: zip([1, 2, 3], ["x", "y"]), next: null };
  let t = p.items.length * 10 + q.items.length;
  const nx = p.next;
  if (nx !== null) {
    t += nx.v;
  }
  const f = first(q.items);
  if (f !== null) {
    t += f.a * 100;
  }
  return t;
}

export function firstLast(n: i64): i64 {
  const xs: i64[] = [];
  for (let i = 0; i < n; i++) {
    xs.push(i * 7);
  }
  const f = first(xs) ?? -1;
  const l = last<i64>(xs) ?? -1;
  const e: string[] = [];
  const g = first(e) ?? "none";
  return f + l * 2 + g.length + count(xs);
}

export function boxedAll(n: i64): i64 {
  const bs = boxAll(repeat(n, 3));
  const fs = boxAll([1.5, 2.5]);
  let t = 0;
  for (let i = 0; i < bs.length; i++) {
    const b = bs[i];
    if (b !== null) {
      t += b.v;
    }
  }
  const f0 = fs[0];
  if (f0 !== null) {
    t += toI64(f0.v);
  }
  return t;
}

export function stacks(n: i64): i64 {
  const s = new Stack<i64>();
  const w = new Stack<string>();
  for (let i = 0; i < n; i++) {
    s.push(i * i);
    w.push("w" + `${i}`);
  }
  const c = s.copy();
  let sum = 0;
  while (true) {
    const v = s.pop();
    if (v === null) {
      break;
    }
    sum += v;
  }
  const top = w.peek() ?? "";
  return sum + c.size() * 1000 + top.length;
}

export function nested(n: i64): i64 {
  const b = twice(n);
  const bs = twice(true);
  const t: Tree<i64> = { v: 1, kids: [leaf<i64>(2), { v: 3, kids: [leaf(4), leaf(5)] }] };
  for (let i = 0; i < n; i++) {
    t.kids.push(leaf(i));
  }
  const words: Tree<string> = { v: "root", kids: [leaf("a")] };
  return b.v.v + (bs.v.v ? 10 : 0) + size(t) * 100 + size(words) * 1000 + depth(n, 5);
}

export function outcomes(n: i64): i64 {
  return okOr(parse(n), -1) + okOr<string>({ kind: "err", msg: "m" }, "fallback").length;
}

export function unions(n: i64): i64 {
  const s: Stack<Shape> = new Stack<Shape>();
  s.push({ kind: "dot" });
  s.push({ kind: "line", len: n });
  const top = s.pop();
  if (top === null) {
    return -1;
  }
  switch (top.kind) {
    case "line":
      return top.len + s.size();
    case "dot":
      return 0;
  }
}

export function linked(n: i64): i64 {
  const c = chain(repeat("z", n));
  const d = chain<i64>([]);
  return chainLength(c) * 10 + chainLength(d);
}

export function shelf(n: i64): f64 {
  const s = new Shelf();
  for (let i = 0; i < n; i++) {
    s.put("item", i + 1);
  }
  const top = s.names.pop() ?? "";
  return toF64(s.sizes.size() + top.length) + s.last.v;
}

export function kept(n: i64): i64 {
  const xs = repeat(n, 4);
  const b = wrap(n * 2);
  later(() => (first(xs) ?? 0) + b.v);
  later(() => {
    const s = new Stack<i64>();
    s.push(n);
    s.push(b.v);
    return s.size() + (s.pop() ?? 0);
  });
  laterText(() => unwrap(wrap("t")));
  return n;
}

export async function loaded(n: i64): Promise<i64> {
  const s = new Stack<Box<i64>>();
  s.push(wrap(n));
  const p = await boxedLoad("tag", n);
  const q = await boxedLoad<i64>(5, n + 1);
  const top = s.pop();
  let t = p.b + q.a + q.b + p.a.length;
  if (top !== null) {
    t += top.v;
  }
  return t;
}

export async function queued(n: i64): Promise<i64> {
  const q = new Queue<string>();
  const a = await q.fill("ab", n);
  const b = await q.fill("c", n + 1);
  const nested = [[n, 2], [3]];
  const head = first(first(nested) ?? []) ?? 0;
  return a * 100 + b * 10 + head;
}
