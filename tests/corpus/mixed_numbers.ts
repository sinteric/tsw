type Line = { price: number; count: i64 };
type Point = { x: number; y: number };
type Row = { name: string; value: number };

const LIMITS = { low: 1, high: 10 };
const STEPS = [1, 2.5, 5] as const;
const ITEMS = [{ name: "a", price: 3 }, { name: "b", price: 2.5 }];
const RATE = 3;

function total(lines: Line[]): number {
  let sum = 0;
  for (const line of lines) {
    sum += line.price * line.count;
  }
  return sum;
}

function mean(xs: number[]): number {
  return xs.reduce((a, b) => a + b, 0) / xs.length;
}

function clamp(v: number, lo: number, hi: number): number {
  return Math.max(lo, Math.min(hi, v));
}

function length(p: Point): number {
  return Math.sqrt(p.x * p.x + p.y * p.y);
}

export function arithmetic(n: i64, x: number): string {
  return `${n * x} ${x - n} ${n + 0.5} ${n / 4} ${1 / 2} ${-n * 0.25} ${n * 2 + x}`;
}

export function compares(n: i64, x: number): string {
  return `${n < x} ${n === x} ${x !== n} ${n >= 2.5} ${n === 1.5} ${[1.5, 2].includes(n)}`;
}

export function picks(n: i64, x: number, b: boolean): number {
  const missing: number | null = b ? null : x;
  return (b ? n : 0.5) + (missing ?? n) + (x || n) + (b ? 1 : x);
}

export function whole_past_the_limit(n: i64): number {
  return n + 0.5;
}

export function wide_unsigned(n: i64): number {
  const x: u64 = toU64(n);
  return x * 0.5;
}

export function small_types(n: i64): number {
  const a: i8 = toI8(n % 100);
  const b: u32 = toU32((n % 1000 + 1000) % 1000);
  return a * 0.5 + b / 8;
}

export function sums(n: i64): string {
  let whole = 0;
  let part = 0;
  for (let i = 0; i < 5; i++) {
    whole += i;
    part += i * 0.5;
  }
  const lines = [{ price: 2.5, count: 3 }, { price: 10, count: n % 100 }];
  return `${whole} ${part} ${total(lines)}`;
}

export function lists(x: number): string {
  const xs = [1, 2, 4];
  const ys = [1, 2];
  ys.push(x);
  const zs = [...ys, 0];
  const ws = [0, ...zs, 1];
  ws[0] = 0.25;
  const grid = [[1, 2], [3, 4.5]];
  let sum = 0;
  for (const row of grid) {
    for (const v of row) {
      sum += v;
    }
  }
  return `${mean(xs)} ${mean(ys)} ${mean(zs)} ${mean(ws)} ${sum}`;
}

export function objects(x: number): string {
  const at = { x: 3, y: 4 };
  const from = { x: 0, y: 0 };
  from.x += x;
  const moved: Point = { ...at, y: 0.5 };
  const marks = [{ v: 0, w: "a" }, { v: x, w: "b" }];
  let sum = 0;
  for (const { v } of marks) {
    sum += v;
  }
  const log = { at: { x: 0 }, seen: [0] };
  log.at.x = 1.5;
  log.seen.push(x);
  return `${length(at)} ${from.x} ${moved.x + moved.y} ${sum} ${log.at.x} ${log.seen[1] ?? -1}`;
}

export function copied_fields(n: i64): string {
  const p = { x: n, y: 2, name: "p" };
  const q: Point = { ...p };
  const xs: i64[] = [1, n];
  const ys: number[] = [...xs, 0.5];
  return `${q.x / 2} ${q.y} ${mean(ys)}`;
}

export function callbacks(n: i64): string {
  const rows: Row[] = ["a", "b"].map((name, i) => ({ name, value: i }));
  const halves = [1, 2, 4].map((v) => v / 2);
  const stats = [1.5, 2, n % 10].reduce(
    (a, v) => ({ sum: a.sum + v, count: a.count + 1, top: Math.max(a.top, v) }),
    { sum: 0, count: 0, top: 0 },
  );
  let seen = 0;
  [1, 2.5].forEach((v) => {
    seen += v;
  });
  return `${rows.reduce((s, r) => s + r.value, 0) / 4} ${mean(halves)} ${stats.sum / stats.count} ${stats.top} ${seen}`;
}

export function constants(x: number): string {
  const inside = x >= LIMITS.low && x <= LIMITS.high;
  let sum = 0;
  for (const s of STEPS) {
    if (s >= x) {
      sum += s;
    }
  }
  return `${inside} ${sum} ${ITEMS.reduce((s, i) => s + i.price, 0)} ${x * RATE}`;
}

export function math(n: i64, x: number): string {
  const top = Math.max(n, 5);
  const low = Math.min(n, x, 2);
  return `${top} ${low} ${Math.abs(-n)} ${Math.floor(n / 3)} ${Math.round(n / 2)} ${clamp(n, 0, 10)} ${Math.sqrt(16)}`;
}

export function nullable(b: boolean): number {
  let best: number | null = null;
  for (const v of [1, 5, 2.5]) {
    if (best === null || v > best) {
      best = v;
    }
  }
  let last: number | null = null;
  if (b) {
    last = 1;
  }
  return (best ?? 0) + (last ?? 0.25);
}

export function steps(): string {
  let sum = 0;
  for (let i = 0; i < 3; i += 0.5) {
    sum += i;
  }
  let half = 10;
  half /= 4;
  return `${sum} ${half}`;
}

export function fixed(n: i64): string {
  return `${n.toFixed(2)} ${(1).toFixed(1)} ${(n / 3).toFixed(3)}`;
}

function rate(high: boolean) {
  if (high) {
    return 1;
  }
  return 0.5;
}

export function inferred(b: boolean): number {
  const pick = (v: boolean) => (v ? 2 : 0.25);
  return rate(b) + rate(!b) * 3 + pick(b);
}

export function chosen(x: number): string {
  switch (x) {
    case 1:
      return "one";
    case 2.5:
      return "two and a half";
    default:
      return "other";
  }
}

const shared = { a: 3 };
const list = [1, 2];

function shifted(shared: { a: i64 }, list: i64[]): i64 {
  return (shared.a << 1) + ((list[0] ?? 0) << 2);
}

export function sameNameAsAConstant(n: i64): i64 {
  return shifted({ a: n % 1000 }, [n % 7]) + shared.a + list.length;
}
