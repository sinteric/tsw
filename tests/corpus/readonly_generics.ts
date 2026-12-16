type Box<T> = { v: T };
type P = { x: i64; y: i64 };
const ORIGIN: Readonly<P> = { x: 0, y: 0 };
const BOXES: readonly Box<i64>[] = [{ v: 1 }, { v: 2 }];
const PS: readonly P[] = [{ x: 3, y: 4 }];
function unbox<T>(b: Readonly<Box<T>>): T {
  return b.v;
}
function first<T>(xs: readonly T[], d: T): T {
  return xs[0] ?? d;
}
function firstA<T>(xs: ReadonlyArray<T>, d: T): T {
  return xs[0] ?? d;
}
function pick<T>(c: boolean, a: T, b: T): T {
  return c ? a : b;
}
export function readonlyGenerics(n: i64): i64 {
  let s: i64 = 0;
  for (const b of BOXES) {
    s = s + unbox(b);
  }
  const p: P = { x: n, y: 1 };
  const q = pick(n > 0, ORIGIN, p);
  const m: P[] = [p];
  const r = first(m, p);
  r.x = 9;
  return s + q.x + first(PS, p).x + firstA(PS, p).y + r.x;
}
