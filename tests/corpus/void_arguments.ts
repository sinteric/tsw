type Box<T> = { value: T; tries: i64 };
async function withRetry<T>(task: () => Promise<T>, attempts = 3): Promise<T> {
  let tries = 0;
  while (true) {
    try {
      return await task();
    } catch (e) {
      tries += 1;
      if (tries >= attempts) throw e;
    }
  }
}
async function kept<T>(task: () => Promise<T>): Promise<T> {
  const r = await task();
  return r;
}
async function boxed<T>(task: () => Promise<T>): Promise<Box<T>> {
  const value = await task();
  return { value, tries: 1 };
}
function plain<T>(f: () => T, log: string[]): T {
  log.push("a");
  const r = f();
  log.push("b");
  return r;
}
function pass<T>(x: T, f: (x: T) => void): void {
  f(x);
}
function twice<T>(f: () => T): T {
  const again = () => f();
  again();
  return pick(again(), 3);
}
function pick<T>(x: T, n: i64): T {
  return x;
}
export async function a(n: i64): Promise<string> {
  const log: string[] = [];
  let left = n % 4;
  await withRetry(async () => {
    log.push(`try ${left}`);
    left -= 1;
    if (left > 0) throw new Error("no");
  });
  await kept(async () => { log.push("kept"); });
  const b = await boxed(async () => { log.push("boxed"); });
  plain(() => { log.push("in"); }, log);
  twice(() => { log.push("t"); });
  twice<void>(() => { log.push("u"); });
  return `${log.join(" ")} ${b.tries}`;
}
