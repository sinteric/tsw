const a: string | i64 = "x";
const b = a as string;
const c = [1, "q"] as (string | i64)[];
const d = "small" as "small" | "large";
const e = 3 as number;
type S = { kind: "a"; n: i64 } | { kind: "b"; t: string } | { kind: "c"; n: i64; m: i64 };
type Row = { v: string | i64 | null; s: S; word: string; k: i64; l: string | i64 | i64[] };
const row: Row = { v: 1, s: { kind: "a", n: 4 }, word: "large", k: 2, l: [3, 4] };
const t = row.s as { kind: "a"; n: i64 };
const ac = row.s as { kind: "a"; n: i64 } | { kind: "c"; n: i64; m: i64 };
const u = [1, 2] satisfies i64[];
const v = row.v as i64;
const v2 = row.v as i64 | null;
const v3 = row.v as string | i64;
const word = row.word as "small" | "large";
const maybe = row.word as "small" | "large" | null;
const k = row.k as 1 | 2 | 3;
const l = row.l as i64[];
const m = row.l as string | i64[];
const deep = { x: row.v as i64, y: [row.word as "large"], z: row.s as { kind: "a"; n: i64 } };
export function run(n: i64): string {
  const here = m;
  const said = v3;
  const mm = typeof here === "object" ? here.length : here.length + 100;
  const vv = typeof said === "string" ? said : `n${said}`;
  return `${b} ${c.length} ${d} ${e} ${t.n} ${ac.n} ${u.length} ${v} ${v2 ?? 9} ${vv} ${word} ${maybe ?? "-"} ${k} ${l.join()} ${mm} ${deep.x} ${deep.y.join()} ${deep.z.n} ${n}`;
}
