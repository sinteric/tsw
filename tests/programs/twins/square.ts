export type Shape = { side: i64 };

type Row = { a: i64; b: i64 };

export const LIMIT: i64 = 40;

const START: i64 = 1;

export function scale(n: i64): i64 {
  return n * 2;
}

export function area(s: Shape): i64 {
  const r: Row = { a: s.side, b: scale(s.side) };
  return r.a * r.b;
}

export class Box {
  n: i64;
  constructor(n: i64) {
    this.n = n + START;
  }
  show(): string {
    return `square ${this.n}`;
  }
}
