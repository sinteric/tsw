type S = { owner: string | null; n: i64 };
type Box<T> = { v: T; n: i64 };
type Res<T> = { ok: true; value: T } | { ok: false; error: string };
function unbox<T>(b: Box<T>): T { return b.v; }
function get<T>(r: Res<T>, or: T): T { return r.ok ? r.value : or; }
function pairUp<A, B>(p: { a: A; b: B }): { b: B; a: A } { return { b: p.b, a: p.a }; }
function good<T>(value: T): Res<T> { return { ok: true, value }; }
export function f(k: i64): string {
  const c = k > 2;
  const s: string | null = c ? "a" : null;
  const t: "a" | null = c ? "a" : null;
  const u: "a" | null = t;
  const d0 = { x: k, y: k };
  const d1 = { a: d0, b: d0 };
  const d2 = { a: d1, b: d1 };
  const d3 = { a: d2, b: d2 };
  const d4 = { a: d3, b: d3 };
  const d5 = { a: d4, b: d4 };
  const d6 = { a: d5, b: d5, z: k };
  const p = pairUp({ a: k, b: "s" });
  const base: S = { owner: null, n: k };
  const w = { ...base, owner: "kim" };
  const tag: "x" | "y" = c ? "x" : "y";
  return `${s ?? "-"} ${u ?? "null"} ${d6.a.b.a.b.a.b.x} ${d6.z} ${p.a}${p.b} ${w.owner.length} ${unbox({ v: "u", n: k })} ${get(good("g"), "h")} ${get({ ok: false, error: "e" }, "or")} ${tag}`;
}
type T2 = { on: boolean; v: "p" } | { on: boolean; v: "q"; z: i64 };
export function g(k: i64): string {
  const kind = k > 1 ? "a" : "b";
  const x: T2 = k > 2 ? { on: true, v: "p" } : { on: false, v: "q", z: k };
  return `${kind} ${x.on} ${x.v === "q" ? x.z : -k}`;
}
