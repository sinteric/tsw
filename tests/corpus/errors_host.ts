declare function askNum(k: i64): i64;
declare function askLater(k: i64): Promise<i64>;
declare function applyNow(f: (x: i64) => i64): i64;
declare function applyText(f: (t: string) => i64): i64;
declare function later(f: () => i64): void;
declare function laterAsync(f: () => Promise<i64>): void;
declare function getItem(k: i64): Item;
declare class Item {
  price(): i64;
  apply(f: (x: i64) => i64): i64;
}

class TooBig extends Error {
  name = "TooBig";
  readonly by: i64;
  constructor(by: i64) {
    super(`over by ${by}`);
    this.by = by;
  }
}

function capped(x: i64, max: i64): i64 {
  if (x > max) {
    throw new TooBig(x - max);
  }
  return x;
}

export function asked(k: i64): string {
  try {
    return `${askNum(k)}`;
  } catch (e) {
    return `${e}`;
  }
}

export function askedPlain(k: i64): i64 {
  return askNum(k) + 1;
}

export function askedAll(k: i64): string {
  const ks = [k, k + 1, k + 2];
  let said = "";
  try {
    said += `${ks.map(askNum).length}`;
  } catch (e) {
    said += e instanceof Error ? e.message : "";
  } finally {
    said += "!";
  }
  const f: (k: i64) => i64 = askNum;
  try {
    for (const x of ks) {
      f(x);
    }
  } catch {
    said += "?";
  }
  return said;
}

export function through(max: i64): i64 {
  try {
    return applyNow((x) => capped(x, max));
  } catch (e) {
    return e instanceof TooBig ? 100 + e.by : -1;
  }
}

export function throughPlain(max: i64): i64 {
  return applyNow((x) => capped(x, max));
}

export function deep(max: i64): string {
  try {
    return `${applyNow((x) => {
      let left = 3;
      try {
        return applyNow((y) => capped(x + y, max));
      } catch (e) {
        if (e instanceof TooBig && e.by > 2) {
          throw new TooBig(e.by * 10);
        }
        throw e;
      } finally {
        left -= 1;
      }
    })}`;
  } catch (e) {
    return `${e}`;
  }
}

export function again(max: i64): i64 {
  let sum = 0;
  for (let i = 0; i < 6; i++) {
    try {
      sum += applyNow((x) => capped(x + i, max));
    } catch {
      sum += 1000;
    }
  }
  return sum;
}

export function item(max: i64): string {
  const it = getItem(max);
  try {
    return `${it.apply((x) => capped(x, max))}`;
  } catch (e) {
    return `${it.price()} ${e}`;
  }
}

export function texts(max: i64): string {
  try {
    return `${applyText((t) => capped(t.length, max))}`;
  } catch (e) {
    return `${e}`;
  }
}

export function kept(max: i64): i64 {
  later(() => capped(5, max));
  later(() => askNum(max));
  later(() => 7);
  return max;
}

export async function waits(k: i64): Promise<string> {
  const word = `k${k}`;
  try {
    const a = await askLater(k);
    const b = await askLater(k + 1);
    return `${a} ${b}`;
  } catch (e) {
    return `${word} ${e}`;
  } finally {
    laterAsync(async () => {
      const v = await askLater(k + 2);
      return v;
    });
  }
}

export async function waitsPlain(k: i64): Promise<i64> {
  const a = await askLater(k);
  return a;
}

export function refusedLast(k: i64): i64 {
  later(() => askNum(k));
  return k;
}
