declare function loadNum(k: i64): Promise<i64>;

type Job = (n: i64) => Promise<i64>;

async function twice(n: i64): Promise<i64> {
  const a = await loadNum(n);
  return a * 2;
}

async function runAll(jobs: Job[], n: i64): Promise<i64> {
  let s: i64 = 0;
  for (const j of jobs) {
    const v = await j(n);
    s = s + v;
  }
  return s;
}

async function each(f: Job, n: i64): Promise<i64> {
  const a = await f(n);
  const b = await f(n + 1);
  return a + b;
}

export async function jobs(n: i64): Promise<i64> {
  const k: i64 = 7;
  const list: Job[] = [twice, async (x) => {
    const v = await loadNum(x);
    return v + k;
  }];
  const r = await runAll(list, n);
  return r;
}

export async function shared(n: i64): Promise<i64> {
  let seen: i64 = 0;
  const r = await each(async (x) => {
    const v = await loadNum(x);
    seen = seen + v;
    return v;
  }, n);
  return r * 1000 + seen;
}
