declare function loadNum(k: i64): Promise<i64>;
declare function later(f: () => i64): void;

type Point = { x: i64; y: i64 };
type Box = { name: string; corner: Point; tags: string[] };
type Res = { kind: "ok"; value: i64 } | { kind: "err"; code: i64 };

const LIMIT: i64 = 10;
const STEP = 3;
const RATE: f64 = 0.25;
const HALF: number = 2;
const DOUBLE = LIMIT * 2 + STEP;
const MASK = (LIMIT << 4) | 5;
const ON = LIMIT > STEP && !false;
const NAME = "tsw";
const TITLE: string = `${NAME}-${LIMIT}`;
const GREETING = "hi " + NAME;
const PICK: i64 = ON ? DOUBLE : -1;
const NOTHING: i64 | null = null;
const ORIGIN: Point = { x: 0, y: -LIMIT };
const BOX: Box = { name: TITLE, corner: ORIGIN, tags: [NAME, "b", GREETING] };
const PRIMES: i64[] = [2, 3, 5, 7, 11, STEP * 5];
const GRID: i64[][] = [[1, 2], [3], PRIMES];
const FAIL: Res = { kind: "err", code: 7 };
const LEN = NAME.length + BOX.tags.length;
const CORNER_Y = BOX.corner.y * 2;

class Counter {
  limit: i64 = LIMIT;
  seen: i64[] = [];
  base: readonly i64[] = PRIMES;
  at: Readonly<Point> = ORIGIN;

  bump(n: i64): i64 {
    if (n > this.limit) {
      return this.limit + this.base.length;
    }
    this.seen.push(n + (this.base[1] ?? 0));
    return this.seen.length + this.at.y;
  }
}

function primes(): readonly i64[] {
  return PRIMES;
}

function origin(): Readonly<Point> {
  return ORIGIN;
}

export function scalars(n: i64): i64 {
  let t = n * LIMIT + STEP - DOUBLE + MASK + PICK + LEN + CORNER_Y;
  if (ON) {
    t += 1;
  }
  return t + (NOTHING ?? 4);
}

export function floats(x: f64): f64 {
  return x * RATE + HALF;
}

export function words(n: i64): string {
  return `${TITLE}/${GREETING}/${n > LIMIT}/${BOX.name}/${BOX.tags[2] ?? ""}`;
}

export function shadow(n: i64): i64 {
  const LIMIT = n + 100;
  return LIMIT + DOUBLE;
}

export function arrays(n: i64): i64 {
  let t = PRIMES.length * 1000;
  for (let i = 0; i < PRIMES.length; i++) {
    t += (PRIMES[i] ?? 0) * n;
  }
  t += (GRID[2] ?? []).length + (GRID[0] ?? []).reduce((a, b) => a + b, 0);
  return t + PRIMES.filter(p => p > n).map(p => p * 2).reduce((a, b) => a + b, 0);
}

export function objects(n: i64): i64 {
  const p = ORIGIN;
  const c = BOX.corner;
  return p.x + p.y * n + c.y + BOX.corner.x;
}

export function copies(n: i64): i64 {
  const xs = primes();
  const o = origin();
  const ys = PRIMES.map(p => p + n);
  ys.push(1);
  const zs: i64[] = [];
  zs.push(xs[0] ?? 0);
  return xs.length * 100 + o.x + o.y + ys.length + (ys[0] ?? 0) + zs.length;
}

export function state(n: i64): i64 {
  const c = new Counter();
  const a = c.bump(n);
  const d = new Counter();
  const b = d.bump(n + 1);
  return a * 1000 + b + PRIMES.length * 10 + ORIGIN.x;
}

export function result(n: i64): i64 {
  const r: Readonly<Res> = n > 3 ? FAIL : { kind: "ok", value: n };
  if (r.kind === "err") {
    return -r.code;
  }
  return r.value;
}

export function inLambda(n: i64): i64 {
  const add = (x: i64): i64 => x + LIMIT + ORIGIN.y;
  return [n, n + 1].map(x => x * STEP).reduce((a, b) => a + add(b), 0);
}

export function kept(n: i64): i64 {
  later(() => LIMIT + (PRIMES[1] ?? 0) + ORIGIN.y);
  return n;
}

export async function waits(n: i64): Promise<i64> {
  const v = await loadNum(n + LIMIT);
  const p = ORIGIN;
  const w = await loadNum(v % 50 + STEP);
  return v + w + p.y + (PRIMES[3] ?? 0);
}
