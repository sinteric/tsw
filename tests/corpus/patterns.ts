type P = { x: i64; y: i64 };
type Point = { x: i64; y: i64 };
type Line = { from: Point; to: Point; name: string };

export function fields(a: i64, b: i64): i64 {
  const p: Point = { x: a, y: b };
  const { x, y } = p;
  const { x: left } = p;
  return x * 10 + y + left;
}

export function nestedFields(a: i64): string {
  const l: Line = { from: { x: a, y: 2 }, to: { x: 3, y: 4 }, name: "l" };
  const { from: { x, y }, to: { x: tx }, name } = l;
  return `${name}:${x},${y},${tx}`;
}

export function parts(): string {
  const xs = ["a", "b"];
  const [a, b, c] = xs;
  return `${a ?? "-"}${b ?? "-"}${c ?? "-"}`;
}

export function withDefault(n: i64): i64 {
  const xs: i64[] = [n];
  const [a = 5, b = 7] = xs;
  return a * 100 + b;
}

export function swap(a: i64, b: i64): string {
  let x = a;
  let y = b;
  [x, y] = [y, x];
  return `${x} ${y}`;
}

export function literal(a: i64): string {
  const [n, s] = [a, "text"];
  let [m, k] = [a, 2];
  m += k;
  return `${n}${s}${m}`;
}

export function restOf(n: i64): string {
  const xs = [n, 2, 3, 4];
  const [first, , ...others] = xs;
  return `${first ?? 0}|${others.map((o) => `${o}`).join(",")}`;
}

export function skip(): i64 {
  const xs = [1, 2, 3];
  const [, second] = xs;
  return second ?? 0;
}

export function taken(a: i64): i64 {
  return add({ x: a, y: 2 }) + firstOf([a, 9]);
}

function add({ x, y }: Point): i64 {
  return x + y;
}

function firstOf([a, b]: i64[]): i64 {
  return (a ?? 0) * 2 + (b ?? 0);
}

export function loop(n: i64): i64 {
  const ps: Point[] = [{ x: n, y: 1 }, { x: 2, y: 3 }];
  let sum = 0;
  for (const { x, y } of ps) {
    sum += x * y;
  }
  return sum;
}

export function mapped(n: i64): string {
  const ps: Point[] = [{ x: n, y: 1 }, { x: 2, y: 3 }];
  return ps.map(({ x, y }) => `${x}/${y}`).join(" ");
}

export function assignFields(n: i64): i64 {
  let x = 0;
  let y = 0;
  const p: Point = { x: n, y: 4 };
  ({ x, y } = p);
  ({ x: y } = p);
  return x * 10 + y;
}

export function assignElems(n: i64): i64 {
  const xs = [n, 2, 3];
  [xs[0], xs[1]] = [xs[1]!, xs[0]!];
  return xs[0]! * 100 + xs[1]!;
}

class Box {
  n: i64;
  ps: P[];
  constructor({ x }: P, extra = 2) {
    this.n = x + extra;
    this.ps = [];
  }
  put({ x, y }: P, times = 1): i64 {
    const { n } = this;
    const add = (k: i64): i64 => (k <= 0 ? n : add(k - 1) + this.n);
    this.ps.push({ x: x + add(times), y });
    const [first] = this.ps;
    return first ? first.x * 10 + first.y : 0;
  }
}
export function box(n: i64): i64 {
  if (n > 1000 || n < -1000) return 0;
  const b = new Box({ x: n, y: 1 });
  const c = new Box({ x: n, y: 1 }, 5);
  return b.put({ x: 1, y: 2 }) + c.put({ x: 1, y: 2 }, 3);
}
export function alias(n: i64): string {
  const p: P = { x: n, y: 2 };
  const ps = [p, p];
  const [a, b] = ps;
  if (a && b) {
    let { x } = a;
    x += 1;
    return `${x} ${a.x} ${b.y}`;
  }
  return "none";
}
type T = { name: string | null; tags: string[] };
export function kept(n: i64): string {
  const t: T = { name: n > 2 ? "big" : null, tags: ["q"] };
  if (t.name !== null) {
    const { name, tags: [tag] } = t;
    return name + (tag ?? "");
  }
  return "null";
}
