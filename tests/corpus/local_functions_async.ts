declare function loadNum(n: i64): Promise<i64>;
export async function later(n: i64): Promise<i64> {
  const get = async (k: i64): Promise<i64> => {
    const v = await loadNum(k);
    return v + 1;
  };
  const a = await get(n);
  const b = await get(2);
  return a * 3 + b;
}
export async function later2(n: i64): Promise<i64> {
  async function get(k: i64) {
    const v = await loadNum(k);
    return v + 1;
  }
  const a = await get(n);
  return a;
}
export async function rounds(n: i64): Promise<i64> {
  let i = 0;
  let s = 0;
  do {
    const v = await loadNum(i);
    s += v;
    i++;
    if (i === 2) continue;
    s += 1;
  } while (i < 4);
  return s;
}
export async function rec(n: i64): Promise<i64> {
  const go = async (k: i64): Promise<i64> => {
    if (k <= 0) return 0;
    const v = await loadNum(k);
    const w = await go(k - 1);
    return v + w;
  };
  if (n > 10) return 0;
  const r = await go(n);
  return r;
}
type P = { x: i64; y: i64 };
export async function dest(n: i64): Promise<i64> {
  const get = async ({ x, y }: P): Promise<P> => {
    const v = await loadNum(x);
    return { x: v, y };
  };
  const { x, y } = await get({ x: n, y: 3 });
  return x + y;
}
export async function destElems(n: i64): Promise<i64> {
  const get = async (k: i64): Promise<i64[]> => {
    const v = await loadNum(k);
    return [v, 1];
  };
  const [a, b] = await get(n);
  let c = 0;
  [c] = [a ?? 3];
  switch (c) {
    case 1: {
      const z = await loadNum(3);
      return z;
    }
    default:
      c += b ?? 0;
  }
  return c;
}

export async function many(n: i64): Promise<i64> {
  if (n > 9 || n < 0) return 0;
  let total = 0;
  async function walk(k: i64): Promise<void> {
    const v = await loadNum(k);
    total += v;
    if (k > 0) await walk(k - 1);
    total += 1;
  }
  await walk(n);
  await walk(1);
  return total;
}
export async function tree(n: i64): Promise<i64> {
  if (n > 5 || n < 0) return 0;
  const go = async (k: i64): Promise<i64> => {
    if (k <= 0) return 1;
    const a = await go(k - 1);
    const v = await loadNum(k);
    const b = await go(k - 2);
    return a + b + v;
  };
  const r = await go(n);
  return r;
}
async function wait(k: i64, plus = 10): Promise<i64> {
  const v = await loadNum(k);
  return v + plus;
}
class W {
  n: i64 = 2;
  async get(k: i64 = 3): Promise<i64> {
    const v = await loadNum(k);
    return v + this.n;
  }
}
export async function defaults(n: i64): Promise<i64> {
  const a = await wait(n);
  const b = await wait(n, 1);
  const go = async (k = 1, m = 2): Promise<i64> => {
    const v = await loadNum(k);
    return v * m;
  };
  const c = await go();
  const d = await go(2, 3);
  const w = new W();
  const e = await w.get();
  return a + b + c + d + e;
}
