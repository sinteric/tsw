const STEP = 3;
type Mode = "fast" | "slow";

function bump(x: i64, by: i64 = STEP, times: i64 = 1): i64 {
  return x + by * times;
}

function label(n: i64, unit: string = "pcs", mode: Mode = "fast"): string {
  return `${n} ${unit} ${mode}`;
}

function scale(x: number, k: number = 2): number {
  return x * k;
}

function pick(xs: i64[], at: i64 | null = null): i64 {
  return at !== null ? (xs[at] ?? -1) : xs.length;
}

class Counter {
  n: i64 = 0;
  add(by: i64 = 1): i64 {
    this.n += by;
    return this.n;
  }
}

export function useBump(n: i64): i64 {
  return bump(n) + bump(n, 2) + bump(n, 2, 5);
}

export function useLabel(n: i64): string {
  return label(n) + "|" + label(n, "kg") + "|" + label(n, "m", "slow");
}

export function useScale(x: f64): f64 {
  return scale(x) + scale(x, 0.5);
}

export function usePick(n: i64): i64 {
  const xs: i64[] = [n, n + 1, n + 2];
  return pick(xs) * 100 + pick(xs, n % 4);
}

export function useCounter(n: i64): i64 {
  const c = new Counter();
  c.add();
  c.add(n % 10);
  return c.add();
}
