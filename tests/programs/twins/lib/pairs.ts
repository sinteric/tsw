type Row = [i64, i64];

export class Failed extends Error {}

export class Map {
  rows: Row[] = [];
  set(k: i64, v: i64): void {
    this.rows.push([k, v]);
  }
  size(): i64 {
    return this.rows.length;
  }
}

export function count(n: i64): i64 {
  const m = new Map();
  for (let i: i64 = 0; i < n % 5; i += 1) {
    m.set(1, i);
  }
  return m.size();
}

export function last<T>(xs: readonly T[]): T | null {
  return xs[xs.length - 1] ?? null;
}
