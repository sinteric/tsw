declare function load(n: i64): Promise<i64>;

async function twice(n: i64): Promise<i64> {
  const y = await load(n);
  return y * 2;
}

export async function inTurn(n: i64): Promise<i64> {
  let sum = 0;
  for (let i = 0; i < n; i++) {
    sum += await twice(i);
  }
  return sum;
}

export async function atOnce(n: i64): Promise<i64> {
  const xs = Array.from({ length: n }, (_, i) => i);
  const ys = await Promise.all(xs.map((x) => twice(x)));
  return ys.reduce((s, y) => s + y, 0);
}
