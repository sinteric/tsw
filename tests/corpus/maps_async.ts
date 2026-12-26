declare function askNum(n: i64): i64;
declare function askLater(n: i64): Promise<i64>;

type Tally = { names: Map<string, i64>; seen: Set<i64> };

export async function gathered(n: i64): Promise<string> {
  const t: Tally = { names: new Map(), seen: new Set() };
  for (let i = 0; i < 12; i++) {
    const got = await askLater(n % 100 + i);
    t.names.set(`k${got % 7}`, (t.names.get(`k${got % 7}`) ?? 0) + got % 10);
    t.seen.add(got % 5);
  }
  return `${[...t.names].map(([k, v]) => `${k}=${v}`).join()} ${[...t.seen].join()}`;
}

export async function walked(n: i64): Promise<string> {
  const m = new Map<i64, string>([[1, "a"], [2, "b"], [3, "c"]]);
  let out = "";
  for (const [k, v] of m) {
    const got = await askLater(k + n % 50);
    out += ` ${k}${v}${got}`;
    if (k < 6) {
      m.set(k + 3, `${v}+`);
    }
    m.delete(k - 1);
  }
  return `${out} ${m.size}`;
}

export async function stepped(n: i64): Promise<i64> {
  const s = new Set<i64>([n, n + 1, n + 2, n]);
  const it = s.values();
  let total = 0;
  while (true) {
    const next = it.next();
    if (next.done) {
      break;
    }
    const got = await askLater(next.value % 1000);
    total += got % 100;
    if (total % 2 === 0) {
      s.delete(next.value);
    }
  }
  return total * 10 + s.size;
}

export async function refused(n: i64): Promise<string> {
  const failed = new Map<i64, string>();
  for (const k of new Set([n % 100, n % 100 + 1, n % 100 + 2])) {
    try {
      const at = await askLater(k);
      const got = askNum(at);
      failed.delete(got);
    } catch (e) {
      failed.set(k, e instanceof Error ? e.message : "?");
    }
  }
  return [...failed].map(([k, why]) => `${k}: ${why}`).join("; ");
}
