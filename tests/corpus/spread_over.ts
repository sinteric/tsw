type S = { w: i64; tags: string[]; at: { x: i64; y: i64 } | null };
const base: S = { w: 1, tags: [], at: null };
const A = { x: { p: 5, q: "a" }, y: 1 };
const B = { ...A, x: { p: 5.9, q: "b" }, y: 2.5 };

export function fromTable(): number { return B.x.p + B.y; }
export function fromLocal(n: i64): number { const a = { x: { p: n }, l: [1] }; const b = { ...a, x: { p: 5.9 }, l: [2.5] }; return b.x.p + b.l[0]!; }

export function inTurn(n: i64): string {
  const a = { ...base, tags: [], at: null };
  const b = { ...a, at: { x: n, y: 2 } };
  const c = { ...b, at: { x: 1.5, y: 2 }, tags: ["q"] };
  const d = { ...c, at: { x: n, y: 2 } };
  const e = { ...b, w: 2.5 };
  const g = { ...b, at: { x: "s" } };
  return `${a.tags.length}${b.at.x}${c.at.x}${d.at.x}${e.w}${g.at.x}${c.tags.join()}`;
}
export function held(): string {
  const o = { fn: (x: i64) => x + 1, m: new Map([["a", 1]]), k: "a" as "a" | "b" };
  const p = { ...o, fn: (x: i64) => x * 2, m: new Map([["b", 2]]), k: "b" };
  return `${p.fn(4)}${p.m.get("b") ?? 0}${p.k}`;
}
