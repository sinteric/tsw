type Plan = "free" | "pro" | "team";
type Row = { price: number; note?: string };
const PLAN = { free: 0, pro: 12, team: 40 } as const;
const HALF = { free: 0, pro: 9.5 };
const ROWS: { free: Row; pro: Row } = { free: { price: 0 }, pro: { price: 9.5, note: "n" } };
const DEEP = { plans: { a: { n: 1 }, b: { n: 2.5 } }, empty: {} } as const;
const SOME: { a?: i64; b?: i64; c: string | null } = { b: 2, c: null };
const DAY = { start: "2026-12-28", end: "2026-12-31" };
const LISTS = { odd: [1, 3], even: [2] };
const ALIAS = PLAN;
const PAID = { pro: ROWS.pro, ...{ team: { price: 20.5 } } };
const pairs: [Plan, i64][] = Object.entries(PLAN);
const wide: readonly (readonly [string, number])[] = Object.entries(PLAN);
const byName = new Map(Object.entries(PLAN));
const all = new Set<string>(Object.keys(DEEP.plans));

function total(xs: readonly number[]): number { return xs.reduce((a, b) => a + b, 0); }
function show(rows: readonly Readonly<Row>[]): string { return rows.map((r) => `${r.price}${r.note ?? "-"}`).join(); }
function first<T>(xs: readonly T[]): T | null { return xs[0] ?? null; }

export function asked(n: i64): string {
  const p: [Plan, i64][] = Object.entries(PLAN);
  const q: [string, number][] = Object.entries(PLAN);
  p.push(["free", n]);
  q.push(["x", 1.5]);
  return `${p.length}${q.map(([k, v]) => `${k}${v}`).join()}${pairs.length}${wide.length}${byName.get("pro") ?? 0}${all.size}`;
}
export function added(): string {
  return `${total(Object.values(PLAN))} ${total(Object.values(HALF))} ${show(Object.values(ROWS))} ${Object.values(DEEP.plans).map((x) => x.n * 2).join()}`;
}
export function some(): string {
  return Object.entries(SOME).map(([k, v]) => `${k}:${v ?? "none"}`).join();
}
export function lists(): string {
  return `${Object.values(DAY).join()} ${Object.entries(DAY).map(([k, v]) => `${k}${v}`).join()} ${Object.values(LISTS).flat().join()} ${Object.values(LISTS).map((x) => x.length).join()}`;
}
export function used(): string {
  return `${Object.keys(ALIAS).join()} ${first(Object.values(PLAN)) ?? 9} ${Math.max(...Object.values(PLAN))} ${Object.keys(PLAN).indexOf("pro")} ${Object.keys(PLAN).includes("team")}`;
}
export function found(x: string): string {
  const known = Object.keys(PLAN).find((k) => k === x);
  const byValue = Object.entries(PLAN).find(([, v]) => v === 12)?.[0] ?? "none";
  const sorted = Object.entries(HALF).sort(([, p], [, q]) => q - p).map(([k]) => k);
  return `${known ?? "?"} ${byValue} ${sorted.join()} ${Object.fromEntries(Object.entries(HALF).map(([k, v]) => [k, v * 2])).pro ?? 0}`;
}
export function same(): string {
  const [first] = Object.values(ROWS);
  const last = Object.entries(LISTS).at(-1);
  return `${first === ROWS.free}${last?.[1] === LISTS.even}${Object.values(PAID).length}${Object.keys(PAID).join()}${Object.values(PAID)[0] === ROWS.pro}`;
}
