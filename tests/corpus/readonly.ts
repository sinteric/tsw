declare function loadNum(k: i64): Promise<i64>;
declare function later(f: () => i64): void;
declare function applyNow(f: (x: i64) => i64): i64;

type Point = { x: i64; y: i64 };
type Box = { name: string; corner: Point; tags: string[] };
type Tag = { readonly id: i64; label: string };
type Res = { kind: "ok"; value: i64 } | { kind: "err"; code: i64 };
type Cart = { items: readonly i64[]; owner: Readonly<Point>; extra: i64[] };

const PRIMES: i64[] = [2, 3, 5, 7];
const MORE: i64[] = [1, ...PRIMES, 11];
const ORIGIN: Point = { x: 0, y: -4 };
const SHIFTED: Point = { ...ORIGIN, x: 5 };
const BOX: Box = { name: "box", corner: ORIGIN, tags: ["a", "b"] };
const GRID: i64[][] = [[1, 2], [3], PRIMES];
const BOXES: Box[] = [BOX, { name: "two", corner: SHIFTED, tags: [] }];
const FAIL: Res = { kind: "err", code: 7 };
const TAG: Tag = { id: 3, label: "t" };

class Keeper {
  readonly seen: readonly i64[] = PRIMES;
  at: Readonly<Point> = ORIGIN;
  own: i64[] = [...PRIMES];

  add(n: i64): i64 {
    this.own.push(n);
    this.at = { x: n, y: n };
    return this.own.length + this.seen.length + this.at.x;
  }
}

function sum(xs: readonly i64[]): i64 {
  return xs.reduce((a, b) => a + b, 0);
}

function deepSum(g: Readonly<i64[][]>): i64 {
  return g.map(r => sum(r)).reduce((a, b) => a + b, 0);
}

function far(p: Readonly<Point>): i64 {
  return p.x * p.x + p.y * p.y;
}

function boxScore(b: Readonly<Box>): i64 {
  return b.tags.length * 100 + far(b.corner) + b.name.length;
}

function code(r: Readonly<Res>): i64 {
  if (r.kind === "err") {
    return -r.code;
  }
  return r.value;
}

function nudge(p: Point, n: i64): i64 {
  p.x = p.x + n;
  return p.x;
}

export function params(n: i64): i64 {
  const mine: i64[] = [n, n + 1];
  const before = sum(mine);
  mine.push(10);
  return sum(PRIMES) + sum(MORE) + before * 1000 + sum(mine) + deepSum(GRID);
}

export function views(n: i64): i64 {
  const mine: i64[] = [n];
  const view: readonly i64[] = mine;
  mine.push(n + 1);
  mine[0] = 9;
  return view.length * 100 + (view[0] ?? 0) + (view[1] ?? 0);
}

export function objects(n: i64): i64 {
  const p: Point = { x: n, y: 2 };
  const ro: Readonly<Point> = p;
  nudge(p, 3);
  return far(ORIGIN) + far(SHIFTED) + far(ro) + boxScore(BOX) + code(FAIL) + ro.x;
}

export function copies(n: i64): i64 {
  const xs = [...PRIMES];
  xs.push(n);
  xs[0] = n * 2;
  const ys = [0, ...PRIMES, n, ...xs];
  ys.push(1);
  const p = { ...ORIGIN };
  p.x = n;
  const q: Point = { ...SHIFTED, y: n };
  return sum(xs) * 10000 + ys.length * 100 + sum(ys) + p.x + far(q) + (PRIMES[0] ?? 0);
}

export function nested(n: i64): i64 {
  const rows = [...GRID];
  rows.push([n]);
  const deep = GRID.map(r => [...r]);
  const first = deep[0] ?? [];
  first.push(n);
  const b = { ...BOX };
  b.name = `${b.name}-${n}`;
  const full: Box = { ...BOX, corner: { ...BOX.corner }, tags: [...BOX.tags] };
  full.tags.push("c");
  full.corner.x = n;
  return (
    rows.length * 1000 +
    deepSum(rows) +
    sum(first) * 10 +
    b.name.length +
    full.tags.length * 100 +
    BOX.tags.length +
    full.corner.x +
    BOX.corner.x
  );
}

export function arrays(n: i64): i64 {
  const big = PRIMES.filter(p => p > n);
  big.push(100);
  const twice = PRIMES.map(p => p * 2);
  twice.push(n);
  const names = BOXES.map(b => b.name);
  names.push("x");
  const corners = BOXES.map(b => b.corner);
  let t = 0;
  PRIMES.forEach(p => {
    t += p;
  });
  const found = BOXES.find(b => b.tags.length === 0);
  const at = PRIMES.findIndex(p => p === n);
  const some = PRIMES.some(p => p > n) ? 1 : 0;
  const every = GRID.every(r => r.length > 0) ? 1 : 0;
  let fl = 0;
  if (found !== null) {
    fl = found.name.length;
  }
  return (
    sum(big) +
    sum(twice) * 10 +
    names.length * 1000 +
    far(corners[1] ?? ORIGIN) +
    t +
    fl +
    at * 7 +
    some +
    every
  );
}

export function choose(n: i64): i64 {
  const own: i64[] = [n];
  const pick = n > 3 ? own : PRIMES;
  const other = n > 3 ? PRIMES : own;
  return sum(pick) + sum(other) * 100;
}

export function state(n: i64): i64 {
  const k = new Keeper();
  const a = k.add(n);
  const c: Cart = { items: PRIMES, owner: ORIGIN, extra: [...PRIMES] };
  c.extra.push(n);
  const d: Cart = { ...c, items: c.extra };
  c.extra.push(1);
  const t: Tag = { ...TAG, label: "u" };
  const u: Tag = { ...t, id: n };
  return a * 1000 + sum(c.items) + sum(d.items) + c.extra.length + far(c.owner) + t.id + u.id;
}

export function captured(n: i64): i64 {
  const xs = PRIMES;
  const p = ORIGIN;
  const add = (k: i64): i64 => k + sum(xs) + p.y;
  later(() => (PRIMES[1] ?? 0) + far(ORIGIN) + (xs[0] ?? 0) + n);
  return add(n) + applyNow((x) => x + (xs[2] ?? 0) + p.y);
}

export async function waits(n: i64): Promise<i64> {
  const xs = PRIMES;
  const v = await loadNum(n);
  const ys = [...xs, v];
  const w = await loadNum(v % 50 + 1);
  ys.push(w);
  return sum(ys) + sum(xs) + far(BOX.corner);
}

export function steps(): readonly i64[] {
  return PRIMES;
}

export function loopConstants(n: i64): i64 {
  let s = n;
  for (const p of PRIMES) {
    s = s * 3 + p;
  }
  for (const row of GRID) {
    for (const v of row) {
      s += v;
    }
  }
  for (const b of BOXES) {
    s += b.corner.x + b.tags.length;
  }
  return s;
}
