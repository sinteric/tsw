type Shape = { kind: "circle"; r: f64 } | { kind: "rect"; w: f64; h: f64 } | { kind: "none" };

type Point = { x: i64; y: i64 };

class Stack {
  items: i64[] = [];
  count: i64 = 0;

  push(v: i64): void {
    this.items.push(v);
    this.count += 1;
  }

  pop(): i64 | null {
    if (this.count === 0) {
      return null;
    }
    this.count -= 1;
    const v = this.items[this.count];
    return v;
  }
}

function area(s: Shape): f64 {
  switch (s.kind) {
    case "circle":
      return 3.0 * s.r * s.r;
    case "rect":
      return s.w * s.h;
    case "none":
      return 0.0;
  }
}

function shape(n: i64): Shape {
  if (n % 3 === 0) {
    return { kind: "circle", r: toF64(n) / 2.0 };
  }
  if (n % 3 === 1) {
    return { kind: "rect", w: toF64(n), h: 1.5 };
  }
  return { kind: "none" };
}

export function areas(n: i64): f64 {
  let total = 0.0;
  for (let i = 0; i < n; i++) {
    total += area(shape(i));
  }
  return total;
}

export function stack(n: i64): i64 {
  const s = new Stack();
  for (let i = 0; i < n; i++) {
    s.push(i * i);
  }
  let sum = 0;
  while (true) {
    const v = s.pop();
    if (v === null) {
      break;
    }
    sum = sum * 3 + v;
  }
  return sum;
}

export function points(n: i64): i64 {
  const ps: Point[] = [];
  for (let i = 0; i < n; i++) {
    ps.push({ x: i, y: n - i });
  }
  let best = 0;
  for (let i = 0; i < ps.length; i++) {
    const p = ps[i];
    if (p !== null && p.x * p.y > best) {
      best = p.x * p.y;
    }
  }
  return best;
}

export function grid(n: i64): i64 {
  let hits = 0;
  for (let i = 0; i < n; i++) {
    for (let j = 0; j < n; j++) {
      if (j > i) {
        continue;
      }
      if (i + j > 12) {
        break;
      }
      hits += 1;
    }
  }
  return hits;
}

export function pick(n: i64): i64 {
  const xs = [4, 8, 15, 16, 23, 42];
  const v = xs[n] ?? -1;
  return n > 2 ? v * 2 : v;
}

export function flags(a: boolean, b: boolean): boolean {
  return (a && !b) || (!a && b);
}

export function mix(x: f64, n: i64): f64 {
  return x * toF64(n) - toF64(toI64(x * 10.0));
}

export function bits(n: i64): i64 {
  return ((n << 3) ^ (n >> 1)) | (n & 5);
}

export function divs(n: i64): i64 {
  return idiv(100, n - 3) + n % 4;
}

export function guard(n: i64): i64 {
  assert(n !== 13);
  return n;
}

export function setOut(n: i64): i64 {
  const xs = [1, 2, 3];
  xs[n] = 9;
  return xs[0] ?? 0;
}
