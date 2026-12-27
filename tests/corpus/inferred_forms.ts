type P = { id: string; n: i64 };
type Shape = { kind: "sq"; side: f64 } | { kind: "none" };
function add(a: i64, b: i64) { return a + b; }
function late(n: i64) { return helper(n) * 2; }
function helper(n: i64) { if (n > 3) { return n; } return add(n, 1); }
function maybe(n: i64) { if (n < 0) return null; return `v${n}`; }
function mk(id: string): P { return { id, n: 1 }; }
function wrap(id: string) { const p = mk(id); return p; }
function nothing(n: i64) { if (n > 0) return; }
function pick<T>(xs: T[], i: i64) { return xs[i]; }
function level(n: i64) { if (n > 10) return "high"; if (n > 5) return "mid"; return "low"; }
const twice = (n: i64) => n * 2;
const typed: (n: i64) => i64 = (n) => twice(n) + 1;
const gen = <T>(x: T) => [x, x];
const word = (n: i64) => { const w = maybe(n); if (w !== null) { return w; } return "none"; };
class Counter {
  n: i64 = 0;
  inc() { this.n += 1; return this.n; }
  both() { return this.inc() + this.inc(); }
}
export function run(n: i64) {
  nothing(n);
  const c = new Counter();
  const w = wrap("a" + word(n));
  const xs = gen(n);
  const l = level(n);
  const say: "high" | "mid" | "low" = l;
  const p = pick(xs, 1) ?? 0;
  return `${late(n)} ${maybe(n) ?? "-"} ${w.id} ${c.both()} ${typed(n)} ${p} ${say}`;
}
export const other = (n: i64): i64 => xsum([n, 2, 3]);
function xsum(xs: i64[]) { return xs.reduce((a, b) => a + b, 0); }
export const third = (n: i64) => { const fs = xsum([n]); return fs; };

type Spot = { y: i64 | null };

export function emptyInAConditional(n: i64): string {
  const spots: Spot[] = [{ y: n }, { y: null }, { y: n + 1 }];
  const known = spots.flatMap((s) => (s.y === null ? [] : [s.y]));
  const words = n > 1 ? [] : ["one", "two"];
  const later = n > 1 ? ["many"] : [];
  return `${known.join(",")} ${words.length} ${later.join("")}`;
}
