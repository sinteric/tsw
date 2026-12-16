declare class Item {
  price(): i64;
  stock(): i64;
}

declare function loadNum(k: i64): Promise<i64>;
declare function loadItem(k: i64): Promise<Item>;

type Point = { x: i64; y: i64 };

function upTo(n: i64): i64[] {
  const xs: i64[] = [];
  for (let i = 0; i < n; i++) {
    xs.push(i * 3 - 7);
  }
  return xs;
}

export function sum(n: i64): i64 {
  let t = 0;
  for (const x of upTo(n)) {
    t += x;
  }
  return t;
}

export function rates(n: i64): f64 {
  const xs: f64[] = [];
  for (let i = 0; i < n; i++) {
    xs.push(toF64(i) / 4.0);
  }
  let t = 0.0;
  for (const x of xs) {
    t = t * 0.5 + x;
  }
  return t;
}

export function skipAndStop(n: i64): i64 {
  let t = 0;
  for (const x of upTo(n)) {
    if (x % 2 === 0) {
      continue;
    }
    if (x > 20) {
      break;
    }
    t = t * 3 + x;
  }
  return t;
}

export function grows(n: i64): i64 {
  const xs: i64[] = [n];
  let seen = 0;
  for (const x of xs) {
    seen += 1;
    if (x > 0 && xs.length < 50) {
      xs.push(x - 1);
      xs.push(idiv(x, 2));
    }
  }
  return seen * 1000 + xs.length;
}

export function rewrite(n: i64): i64 {
  const xs = upTo(n);
  let t = 0;
  for (const x of xs) {
    xs[0] = x * 2;
    t += x + (xs[0] ?? 0);
  }
  return t;
}

export function letVar(n: i64): i64 {
  const xs = upTo(n);
  let t = 0;
  for (let x of xs) {
    x = x * x;
    t += x;
  }
  return t + (xs[1] ?? 0);
}

export function nested(n: i64): i64 {
  const xs = upTo(n % 15);
  let t = 0;
  for (const a of xs) {
    for (const b of xs) {
      if (b > a) {
        break;
      }
      t += a * b;
    }
  }
  return t;
}

export function words(n: i64): string {
  const ws: string[] = ["a", "bc", "def"];
  let s = "";
  for (const w of ws) {
    if (w.length > n) {
      continue;
    }
    s += `${w}:${w.length};`;
  }
  return s;
}

export function points(n: i64): i64 {
  const ps: Point[] = [];
  for (let i = 0; i < n; i++) {
    ps.push({ x: i, y: i * i });
  }
  let t = 0;
  for (const p of ps) {
    p.y = p.y - p.x;
    t += p.y;
  }
  for (const p of ps) {
    t += p.y * 2;
  }
  return t;
}

export function inLambda(n: i64): i64 {
  const rows: i64[][] = [];
  for (let i = 0; i < n % 15; i++) {
    rows.push(upTo(i));
  }
  const sums = rows.map(r => {
    let t = 0;
    for (const x of r) {
      t += x;
    }
    return t;
  });
  const total = (r: i64[]): i64 => {
    let t = 0;
    for (const x of r) {
      if (x < 0) {
        continue;
      }
      t += x;
    }
    return t;
  };
  return total(sums) + sums.length;
}

export function empty(n: i64): i64 {
  const xs: i64[] = [];
  let t = n;
  for (const x of xs) {
    t += x;
  }
  return t;
}

export async function loads(n: i64): Promise<i64> {
  let t = 0;
  for (const k of upTo(n)) {
    const v = await loadNum(k + 10);
    t += v % 1000;
  }
  return t;
}

export async function loadsGrow(n: i64): Promise<i64> {
  const ks: i64[] = [n];
  let t = 0;
  for (const k of ks) {
    const v = await loadNum(k);
    if (k > 0 && ks.length < 12) {
      ks.push(k - 1);
    }
    if (v % 3 === 0) {
      continue;
    }
    t = t * 7 + (v % 100);
    if (t > 100000) {
      break;
    }
  }
  return t + ks.length;
}

export async function loadsNested(n: i64): Promise<i64> {
  const ks = upTo(n % 8);
  let t = 0;
  for (const a of ks) {
    let row = 0;
    for (const b of ks) {
      if (b > a) {
        break;
      }
      const it = await loadItem(a * 31 + b);
      const p = it.price();
      drop(it);
      row += p % 50;
    }
    const w = await loadNum(a);
    t += row * (w % 7);
  }
  return t;
}

export async function loadsPoints(n: i64): Promise<i64> {
  const ps: Point[] = [];
  for (let i = 0; i < n; i++) {
    ps.push({ x: i, y: 0 });
  }
  for (const p of ps) {
    const v = await loadNum(p.x);
    p.y = v % 1000;
  }
  let t = 0;
  for (const p of ps) {
    t += p.y;
  }
  return t;
}

export async function indexNested(n: i64): Promise<i64> {
  const m = n % 5;
  let t = 0;
  for (let a = 0; a < m; a++) {
    let row = 0;
    let b = 0;
    while (b < a) {
      const v = await loadNum(a * 31 + b);
      row += v % 50;
      b += 1;
    }
    const w = await loadNum(a);
    t += row * (w % 7);
  }
  return t;
}

export async function twoLoops(n: i64): Promise<i64> {
  let t = 0;
  for (let i = 0; i < n % 6; i++) {
    const v = await loadNum(i);
    t += v % 10;
  }
  for (const k of upTo(n % 6)) {
    const v = await loadNum(k + 3);
    t = t * 2 + (v % 10);
  }
  return t;
}
