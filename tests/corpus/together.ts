declare function loadNum(k: i64): Promise<i64>;
declare function askLater(k: i64): Promise<i64>;
class Log {
  #lines: string[] = [];
  add(text: string): void {
    this.#lines.push(text);
    console.log(text);
  }
  text(): string {
    return this.#lines.join(",");
  }
}
async function twice(log: Log, n: i64): Promise<i64> {
  log.add(`a${n}`);
  const x = await loadNum(n);
  log.add(`b${n}`);
  const y = await loadNum(n + 1);
  log.add(`c${n}`);
  return x - y;
}
async function atOnce(log: Log, n: i64): Promise<string> {
  log.add(`now${n}`);
  return `v${n}`;
}
async function deep(log: Log, n: i64): Promise<i64> {
  if (n <= 0) {
    return 0;
  }
  const below = await deep(log, n - 1);
  log.add(`d${n}`);
  return below + 1;
}
export async function written(a: i64): Promise<string> {
  const log = new Log();
  const [x, s, d, z] = await Promise.all([twice(log, a), atOnce(log, a), deep(log, 3), loadNum(a)]);
  log.add("end");
  return `${x} ${s} ${d} ${z} ${log.text()}`;
}
export async function mapped(a: i64, count: i64): Promise<string> {
  const log = new Log();
  const xs: i64[] = [];
  for (let i = 0; i < count % 9; i++) {
    xs.push(a + i);
  }
  const ys = await Promise.all(xs.map((x) => twice(log, x)));
  const zs = await Promise.all(xs.map(async (x, i) => {
    const y = await loadNum(x);
    log.add(`m${i}`);
    return y + i;
  }));
  return `${ys.join(" ")} ${zs.join(" ")} ${log.text()}`;
}
async function pair(log: Log, n: i64): Promise<i64> {
  const [a, b] = await Promise.all([twice(log, n), deep(log, n % 4)]);
  log.add(`pair${n}`);
  return a + b;
}
export async function nested(a: i64): Promise<string> {
  const log = new Log();
  const xs = await Promise.all([pair(log, a), pair(log, a + 1), loadNum(1)]);
  const [y] = xs;
  return `${y} ${xs[1]} ${log.text()}`;
}
export async function refused(a: i64): Promise<string> {
  const log = new Log();
  try {
    const xs = await Promise.all([askLater(a), askLater(a + 5), twice(log, a), askLater(a + 1)]);
    return `${xs[0]} ${log.text()}`;
  } catch (e) {
    return `${e} ${log.text()}`;
  } finally {
    log.add("finally");
  }
}
async function fails(log: Log, n: i64, wait: i64): Promise<i64> {
  for (let i = 0; i < wait; i++) {
    await loadNum(i);
    log.add(`w${n}`);
  }
  throw new Error(`failed ${n}`);
}
export async function first(a: i64): Promise<string> {
  const log = new Log();
  try {
    await Promise.all([fails(log, 1, 2), fails(log, 2, 1), fails(log, 3, 4), twice(log, a)]);
  } catch (e) {
    if (e instanceof Error) {
      return `${e.message} ${log.text()}`;
    }
  }
  return "none";
}
export async function nothing(a: i64): Promise<string> {
  const log = new Log();
  const done = async (n: i64): Promise<void> => {
    await loadNum(n);
    log.add(`done${n}`);
  };
  await Promise.all([done(a), done(a + 1)]);
  const none: i64[] = [];
  await Promise.all(none.map((n) => done(n)));
  await Promise.all([1, 2, 3].map((n) => done(n)));
  return log.text();
}
export async function counted(a: i64): Promise<i64> {
  let sum = 0;
  await Promise.all([1, 2, 3].map(async (n) => {
    const before = sum;
    await loadNum(n);
    sum = before + a % 100;
  }));
  return sum;
}
export async function stops(a: i64): Promise<i64> {
  const zero = async (n: i64): Promise<i64> => {
    const x = await loadNum(n);
    console.log(`zero ${n}`);
    return idiv(x, n % 3);
  };
  const [x, y] = await Promise.all([zero(a), zero(a + 1)]);
  return x + y;
}
