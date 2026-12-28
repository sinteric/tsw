declare function loadNum(id: i64): Promise<i64>;

async function work(n: i64): Promise<i64> {
  return (await loadNum(n)) + 1;
}

export async function a(n: i64): Promise<i64> {
  const xs = await Promise.all(Array.from({ length: 3 }, (_, i) => work(i + n)));
  return xs.reduce((a, b) => a + b, 0);
}

export async function c(n: i64): Promise<string> {
  const order: string[] = [];
  const one = async (_: unknown, i: i64): Promise<i64> => {
    order.push(`b${i}`);
    const v = await work(i);
    order.push(`e${i}`);
    return v;
  };
  const got = await Promise.all(Array.from({ length: n % 6 }, one));
  const m = await Promise.all(Array.from(new Map([["a", n]]), ([k, v]) => work(v)));
  return `${order.join()} ${got.join()} ${m.join()}`;
}

export async function b(n: i64): Promise<i64> {
  const ids = [n, 1, 2, 3];
  const out: i64[] = [];
  let at = 0;
  const worker = async (): Promise<void> => {
    while (at < ids.length) {
      const i = at++;
      out.push(await work(ids[i]!));
    }
  };
  await Promise.all(Array.from({ length: 2 }, worker));
  await Promise.all(Array.from({ length: 2 }, () => worker()));
  await Promise.all(Array.from([1, 2], (x) => work(x)));
  await Promise.all(
    Array.from(new Set([1, 2]), async (x) => {
      out.push(x);
    }),
  );
  return out.reduce((a, b) => a + b, 0);
}
