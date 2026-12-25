const NAMES = ["red", "green", "blue"] as const;
const LEVELS = [1, 2, 3] as const;
const MIX = { kind: "box", size: 3, on: true, deep: { tags: ["a", "b"], n: -4 } } as const;
const ROWS = [{ id: "a", rank: 1 }, { id: "b", rank: 2 }] as const;
const MORE = [...NAMES, "black"] as const;
const PAIRS = [[1, 2], [3, 4]] as const;
type Color = "red" | "green" | "blue";

export function first(): string { return NAMES[0]; }
export function count(): i64 { return NAMES.length + MORE.length; }
export function pick(i: i64): string { return NAMES[i] ?? "none"; }
export function joined(): string { return MORE.join(", "); }
export function isColor(s: string): boolean {
  for (const n of NAMES) if (n === s) return true;
  return false;
}
export function color(i: i64): string {
  const c: Color = NAMES[i] ?? "blue";
  switch (c) { case "red": return "R"; case "green": return "G"; case "blue": return "B"; }
}
export function sum(): i64 { let t = 0; for (const l of LEVELS) t += l; return t; }
export function mix(): string { return `${MIX.kind} ${MIX.size} ${MIX.on} ${MIX.deep.tags.join("+")} ${MIX.deep.n}`; }
export function rows(): string { return ROWS.map((r) => `${r.id}${r.rank}`).join(" "); }
export function rank(id: string): i64 { for (const r of ROWS) if (r.id === id) return r.rank; return 0; }
export function pairs(): i64 { let t = 0; for (const [a, b] of PAIRS) t += a * b; return t; }
export function local(n: i64): i64 {
  const xs = [n > 1 ? 1 : 2, 5] as const;
  return xs[1];
}
export function apart(): string { const [a, , c] = NAMES; const [h, ...rest] = MORE; return a + c + h + rest.join("-"); }
type Opts = { readonly kind: string; readonly size: i64 };
function show(o: Opts): string { return `${o.kind}:${o.size}`; }
function total(xs: readonly i64[]): i64 { return xs.reduce((a, b) => a + b, 0); }
export function given(): string { return `${show({ kind: "q", size: 9 } as const)} ${total(LEVELS)} ${total([7, 8] as const)}`; }
export function floats(): f64 { const xs = [1.5, 2.5] as const; return xs[0] + xs[1]; }
const BAG = { ab: 1, ok: true } as const;
export function bag(): i64 { return BAG.ab + (BAG.ok ? 1 : 0); }
export function text(): string { const s = "hi" as const; const n = -3 as const; const b = true as const; return `${s}${n}${b}`; }
