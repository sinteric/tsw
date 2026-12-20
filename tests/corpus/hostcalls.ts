declare class Item {
  price(): i64;
  stock(): i64;
}

declare function getNum(k: i64): i64;
declare function loadNum(k: i64): Promise<i64>;
declare function getItem(k: i64): Item;
declare function loadItem(k: i64): Promise<Item>;

type Line = { kind: "ok"; total: i64 } | { kind: "short"; missing: i64 } | { kind: "free" };

function line(it: Item, want: i64): Line {
  const p = it.price();
  const s = it.stock();
  if (p <= 0) {
    return { kind: "free" };
  }
  if (s < want) {
    return { kind: "short", missing: want - s };
  }
  return { kind: "ok", total: p * want };
}

export function syncSum(n: i64): i64 {
  let t = 0;
  for (let i = 0; i < n; i++) {
    t += getNum(i);
  }
  return t;
}

export function syncItems(n: i64): i64 {
  let t = 0;
  for (let i = 0; i < n; i++) {
    const it = getItem(i * 3 + 1);
    const l = line(it, 2);
    drop(it);
    if (l.kind === "ok") {
      t += l.total;
    } else if (l.kind === "short") {
      t -= l.missing;
    }
  }
  return t;
}

async function one(k: i64): Promise<i64> {
  const a = await loadNum(k);
  const b = await loadNum(a % 97);
  return a + b;
}

export async function chain(n: i64): Promise<i64> {
  let t = 0;
  for (let i = 0; i < n; i++) {
    const v = await one(i + n);
    t += v % 1000;
  }
  return t;
}

export async function order(n: i64): Promise<i64> {
  let t = 0;
  let shorts = 0;
  for (let i = 0; i < n; i++) {
    const it = await loadItem(i * 7 + n);
    const l = line(it, 3);
    drop(it);
    switch (l.kind) {
      case "ok":
        t += l.total;
        break;
      case "short":
        shorts += 1;
        break;
      case "free":
        break;
    }
  }
  return t * 10 + shorts;
}

export async function early(n: i64): Promise<boolean> {
  const a = await loadNum(n);
  if (a % 2 === 0) {
    return true;
  }
  const b = await loadNum(a);
  return b % 3 === 0;
}

export async function failing(n: i64): Promise<i64> {
  const a = await loadNum(n);
  const xs = [a, a + 1];
  xs[n] = 0;
  return xs[0] ?? 0;
}

async function maybeNum(k: i64): Promise<i64 | null> {
  const a = await loadNum(k);
  if (a % 3 === 0) {
    return null;
  }
  return a;
}

async function maybeHalf(k: i64): Promise<f64 | null> {
  const a = await loadNum(k);
  if (a % 4 === 1) {
    return null;
  }
  return 0.5;
}

async function maybeOdd(k: i64): Promise<boolean | null> {
  const a = await loadNum(k);
  if (a % 5 === 0) {
    return null;
  }
  return a % 2 === 1;
}

export async function maybes(n: i64): Promise<i64> {
  let t = 0;
  let h = 0.0;
  for (let i = 0; i < n; i++) {
    const v = await maybeNum(i + n);
    const o = await maybeOdd(i);
    const f = await maybeHalf(i * 3);
    t += (v ?? 7) % 1000;
    if (o !== null) {
      t += o ? 1 : 2;
    }
    h += f ?? 0.25;
  }
  return t * 100 + toI64(h * 4.0);
}
