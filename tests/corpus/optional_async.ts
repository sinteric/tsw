declare function loadNum(id: i64): Promise<i64>;
declare function laterWith(f: (n: i64) => i64): void;
type Step = { n: i64; wait?: i64; next?: Step };
function step(n: i64): Step | null {
  if (n < 0) {
    return null;
  }
  return n === 0 ? { n } : { n, wait: n * 10, next: { n: n + 1 } };
}
export async function through(n: i64): Promise<i64> {
  const s = step(n);
  const a = await loadNum(s?.next?.n ?? 1);
  const w = s?.wait;
  const b = await loadNum(2);
  if (w != null) {
    return a + b + w;
  }
  return s?.next?.wait ?? a;
}
export async function branch(n: i64): Promise<string> {
  const s = step(n);
  if (s?.next) {
    const v = await loadNum(s.next.n);
    return `next ${v} ${s.next.n} ${s.wait ?? -1}`;
  }
  const t: Step = { n: 1 };
  const v = await loadNum(t.wait ?? 5);
  t.wait = v;
  return `${s?.n ?? -1} ${t.wait}`;
}
export async function sent(n: i64, by?: i64): Promise<i64> {
  const plus = async (k: i64, more?: i64): Promise<i64> => {
    const v = await loadNum(k);
    return v + (more ?? 0);
  };
  const a = await plus(n);
  const b = await plus(n, by);
  return a * 100 + b;
}
export function kept(n: i64): i64 {
  const s = step(n);
  const { wait = 7, next } = s ?? { n: 0 };
  laterWith((k) => (s?.next?.n ?? 50) + wait + k);
  laterWith((k) => next?.n ?? k);
  return [1, 2, 3].map((x) => x + (s?.wait ?? wait)).reduce((a, b) => a + b, 0);
}
