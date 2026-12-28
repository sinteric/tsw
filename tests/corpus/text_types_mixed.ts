type YM = `${number}-${number}`;
type Plain = `abc`;
type Two = `a` | "b" | `c${i64}`;
type Hex = `#${string}`;
type Tag = { kind: `v${1 | 2}`; n: i64 } | { kind: "w"; s: Hex };
export function u(n: i64): string {
  const x: unknown = `${n}-1`;
  const y = x as YM;
  const p: Plain = "abc";
  const t: Two = `c${n}`;
  const d: unknown = { a: y, b: [t, p] };
  return JSON.stringify(d) + y;
}
export function tag(n: i64): string {
  const all: Tag[] = [
    { kind: "v1", n },
    { kind: "w", s: `#${n}` },
    { kind: "v2", n: 3 },
  ];
  return all.map((t) => (t.kind === "w" ? t.s : `${t.kind}${t.n}`)).join();
}
type Pair = [YM, Hex];
const PAIRS: readonly Pair[] = [
  ["1-2", "#a"],
  ["3-4", "#b"],
];
const NAMES = { a: "1-1", b: `${2}-2` } as const;
export function pairs(n: i64): string {
  const [ym, hex] = PAIRS[n > 0 ? 1 : 0]!;
  const q: YM = NAMES.b;
  return ym + hex + q;
}
function box<T>(x: T): { x: T } {
  return { x };
}
export function boxed(n: i64): string {
  const b = box<YM>(`${n}-2`);
  const c: YM = b.x;
  return c;
}
export function sets(n: i64): string {
  const s = new Set<YM>(["1-1", `${n}-1`]);
  const r: Record<string, YM> = { a: "1-1" };
  r["b"] = `${n}-3`;
  return `${s.size}${Object.values(r).join()}${[...s].sort().join()}`;
}
function* gen(n: i64): Generator<YM> {
  yield "1-1";
  for (let i: i64 = 0; i < 3; i++) yield `${i}-${n}`;
}
export function gens(n: i64): string {
  return [...gen(n)].join();
}
export function thrown(n: i64): string {
  try {
    const x = n > 1 ? "z" : "1-1";
    if (x === "z") throw new Error(x);
    return x as YM;
  } catch (e) {
    return "c";
  }
}
export function opt(a: i64): string {
  const f = (m?: YM, h: Hex = "#0"): string => `${m ?? "none"}${h}`;
  return f() + f(`${a}-1`) + f("1-1", `#${a}`);
}
export function let1(n: i64): string {
  let m: YM = "0-0";
  for (let i: i64 = 0; i < 4; i++) {
    if (i === n) m = `${i}-${n}`;
  }
  let o: YM | null = null;
  if (n > 1) o = m;
  return m + (o ?? "null");
}
export function redu(n: i64): string {
  const all = [1, 2, n].map((k): YM => `${k}-0`);
  const best = all.reduce((a, b) => (a > b ? a : b));
  const found: YM | null = all.find((k) => k.startsWith("2")) ?? null;
  return best + (found ?? "");
}
export function f64s(x: f64): string {
  const m: `v${number}` = `v${x}`;
  const y = m as string as `v${number}`;
  return y;
}
export function idx(n: i64): string {
  const all: YM[] = ["1-1", `${n}-1`];
  const a: YM = all[1]!;
  all[0] = a;
  return all.join();
}
