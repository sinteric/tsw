use harness::Checker;

const PROGRAMS: &[(&str, &str)] = &[
    (
        "nullable fields read, narrowed and set",
        "type Item = { id: i64; price: f64 | null; count: i64 | null; done: boolean | null; name: string };

function total(it: Item): f64 {
  const c = it.count ?? 1;
  const p = it.price;
  if (p === null) {
    return 0.0;
  }
  return p * toF64(c);
}

export function f(n: i64): string {
  const a: Item = { id: n, price: null, count: null, done: null, name: \"a\" };
  const b: Item = { id: n + 1, price: 2.5, count: n, done: n % 2 === 0, name: \"b\" };
  let s = total(a) + total(b);
  a.count = 3;
  a.price = 1.5;
  s = s + total(a);
  b.count = null;
  s = s + total(b);
  const d = b.done;
  const flag = d === null ? \"none\" : d ? \"yes\" : \"no\";
  a.done = d;
  return `${s} ${flag} ${a.done ?? false} ${a.id} ${b.name}`;
}",
    ),
    (
        "array of nullable numbers",
        "export function f(n: i64): string {
  const xs: (i64 | null)[] = [1, null, n];
  xs.push(null);
  xs.push(n * 2);
  let sum = 0;
  let nulls = 0;
  for (const x of xs) {
    if (x === null) {
      nulls = nulls + 1;
    } else {
      sum = sum + x;
    }
  }
  const first = xs[0] ?? -1;
  const second = xs[1] ?? -2;
  const past = xs[99] ?? -3;
  xs[1] = 7;
  xs[0] = null;
  const last = xs[xs.length - 1] ?? -4;
  return `${sum} ${nulls} ${first} ${second} ${past} ${xs[1] ?? 0} ${xs[0] ?? 0} ${last} ${xs.length}`;
}",
    ),
    (
        "map, filter and find with nullable elements",
        "function half(k: i64): i64 | null {
  return k % 2 === 0 ? idiv(k, 2) : null;
}

export function f(n: i64): string {
  const ks: i64[] = [];
  for (let i = 0; i < n; i++) {
    ks.push(i);
  }
  const hs = ks.map((k) => half(k));
  const kept = hs.filter((h) => h !== null);
  const big = hs.find((h) => h !== null && h > 2);
  const at = hs.findIndex((h) => h === null);
  const some = hs.some((h) => h === null);
  const total = hs.reduce((acc, h) => acc + (h ?? 100), 0);
  const back = hs.slice(1, 3).reverse();
  return `${hs.length} ${kept.length} ${big ?? -1} ${at} ${some} ${total} ${back.length} ${back[0] ?? -9}`;
}",
    ),
    (
        "nullable floats, booleans and string unions in arrays",
        "type Size = \"s\" | \"m\" | \"l\";

export function f(n: i64): string {
  const ws: (f64 | null)[] = [0.5, null, toF64(n)];
  const bs: (boolean | null)[] = [true, null, n > 2];
  const ss: (Size | null)[] = [\"s\", null, n > 2 ? \"l\" : \"m\"];
  let w = 0.0;
  for (const x of ws) {
    w = w + (x ?? 10.0);
  }
  let t = 0;
  for (const b of bs) {
    t = t * 3 + (b === null ? 2 : b ? 1 : 0);
  }
  let out = \"\";
  for (const s of ss) {
    out = out + (s ?? \"-\");
  }
  return `${w} ${t} ${out}`;
}",
    ),
    (
        "nullable strings and records in arrays",
        "type P = { x: i64; y: i64 | null };

export function f(n: i64): string {
  const names: (string | null)[] = [\"a\", null, `n${n}`];
  const ps: (P | null)[] = [{ x: 1, y: null }, null, { x: n, y: n + 1 }];
  let s = \"\";
  for (const name of names) {
    s = s + (name ?? \"?\");
  }
  let t = 0;
  for (const p of ps) {
    if (p !== null) {
      t = t + p.x * 10 + (p.y ?? 0);
    }
  }
  return `${s} ${t}`;
}",
    ),
    (
        "records with many nullable fields survive collection",
        "type Cell = { a: i64 | null; b: string; c: f64 | null; d: boolean | null; e: string | null };

export function f(n: i64): string {
  const cells: Cell[] = [];
  for (let i = 0; i < n * 2000; i++) {
    const keep: Cell = {
      a: i % 3 === 0 ? null : i,
      b: `b${i}`,
      c: i % 5 === 0 ? null : toF64(i) / 2.0,
      d: i % 7 === 0 ? null : i % 2 === 0,
      e: i % 4 === 0 ? null : `e${i}`,
    };
    if (i % 100 === 0) {
      cells.push(keep);
    }
  }
  let s = 0;
  let text = \"\";
  for (const c of cells) {
    const d = c.d;
    s = s + (c.a ?? 1) + (d === null ? 5 : d ? 3 : 2);
    text = text + c.b + (c.e ?? \"_\");
    const cc = c.c;
    if (cc !== null) {
      s = s + toI64(cc);
    }
  }
  return `${cells.length} ${s} ${text.length}`;
}",
    ),
    (
        "class with nullable fields",
        "class Counter {
  best: i64 | null = null;
  ratio: f64 | null;
  seen: boolean | null = null;

  constructor(r: f64 | null) {
    this.ratio = r;
  }

  add(k: i64): void {
    const b = this.best;
    if (b === null || k > b) {
      this.best = k;
    }
    this.seen = k % 2 === 0;
  }
}

export function f(n: i64): string {
  const c = new Counter(n > 3 ? 1.5 : null);
  const before = c.best ?? -1;
  for (let i = 0; i < n; i++) {
    c.add((i * 7) % 5);
  }
  return `${before} ${c.best ?? -1} ${c.ratio ?? 0.0} ${c.seen ?? false}`;
}",
    ),
    (
        "nested arrays and spread copies",
        "type Row = { id: i64; score: i64 | null };

export function f(n: i64): string {
  const grid: (i64 | null)[][] = [[1, null], [null, n]];
  const top = grid[0];
  if (top !== null) {
    top.push(n);
  }
  let s = 0;
  for (const row of grid) {
    for (const v of row) {
      s = s * 2 + (v ?? 1);
    }
  }
  const r: Row = { id: n, score: null };
  const r2: Row = { ...r, score: n * 3 };
  const r3: Row = { ...r2, id: 0 };
  return `${s} ${r.score ?? -1} ${r2.score ?? -1} ${r3.score ?? -1} ${r3.id}`;
}",
    ),
    (
        "tagged union variants with nullable fields",
        "type Shape = { kind: \"dot\"; at: i64 | null } | { kind: \"box\"; w: f64 | null; h: i64 };

function area(s: Shape): f64 {
  switch (s.kind) {
    case \"dot\":
      return toF64(s.at ?? 0);
    case \"box\":
      return (s.w ?? 1.0) * toF64(s.h);
  }
}

export function f(n: i64): string {
  const ss: Shape[] = [{ kind: \"dot\", at: null }, { kind: \"dot\", at: n }, { kind: \"box\", w: null, h: n }, { kind: \"box\", w: 2.5, h: 2 }];
  let t = 0.0;
  for (const s of ss) {
    t = t + area(s);
  }
  return `${t}`;
}",
    ),
    (
        "sort, spread and constants",
        "type Z = { n: i64 | null; f: f64 | null };
const START: (i64 | null)[] = [3, null, 1];
const ZERO: Z = { n: null, f: 0.25 };

export function f(n: i64): string {
  const xs: (i64 | null)[] = [...START, n, null, 2];
  const sorted = xs.toSorted((a, b) => (a ?? 100) - (b ?? 100));
  xs.sort((a, b) => (b ?? -1) - (a ?? -1));
  const p = sorted[0];
  const q = sorted[sorted.length - 1];
  let s = \"\";
  for (const x of sorted) {
    s = s + (x === null ? \"n\" : `${x}`) + \",\";
  }
  let t = \"\";
  for (const x of xs) {
    t = t + (x === null ? \"n\" : `${x}`) + \",\";
  }
  return `${s} ${t} ${p ?? -1} ${q ?? -1} ${ZERO.n ?? -1} ${ZERO.f ?? -1.0}`;
}",
    ),
    (
        "closures and async functions keep nullable parts",
        "type Acc = { best: i64 | null; seen: (i64 | null)[] };

async function step(a: Acc, k: i64): Promise<i64> {
  a.seen.push(k % 3 === 0 ? null : k);
  const b = a.best;
  if (b === null || k > b) {
    a.best = k;
  }
  return k;
}

export async function f(n: i64): Promise<string> {
  const a: Acc = { best: null, seen: [] };
  for (let i = 0; i < n; i++) {
    await step(a, (i * 5) % 7);
  }
  const add = (k: i64): i64 => k + (a.best ?? 0);
  const sum = a.seen.reduce((acc, x) => acc + (x ?? 0), 0);
  return `${a.best ?? -1} ${a.seen.length} ${sum} ${add(1)}`;
}",
    ),
    (
        "destructuring nullable scalar and string-union fields",
        "type Size = \"s\" | \"m\" | \"l\";
type Row = {
  count: i64 | null;
  price: f64 | null;
  done: boolean | null;
  size: Size | null;
  note: string | null;
};
declare function loadNum(k: i64): Promise<i64>;

export async function f(n: i64): Promise<string> {
  const r: Row = {
    count: n % 2 === 0 ? n : null,
    price: n > 2 ? 1.5 : null,
    done: n % 3 === 0 ? null : n % 2 === 0,
    size: n > 1 ? \"l\" : null,
    note: n > 0 ? `n${n}` : null,
  };
  const { count, price, done, size, note } = r;
  let { count: c, done: d } = r;
  const extra = await loadNum(n);
  if (c === null) {
    c = extra;
  }
  const flag = d ?? false;
  const df = done === null ? \"none\" : done ? \"yes\" : \"no\";
  return `${count ?? -1} ${price ?? -1.0} ${df} ${size ?? \"-\"} ${note ?? \"_\"} ${c ?? -1} ${flag}`;
}",
    ),
];

#[test]
fn nullable_parts_match_node() {
    let mut c = Checker::new().expect("node and wasmtime start");
    for (name, src) in PROGRAMS {
        if let Err(m) = c.check(src) {
            panic!("{name}: {m}");
        }
    }
}
