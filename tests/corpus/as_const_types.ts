type Opts = { readonly kind: string; readonly size: f64; readonly max: i64 | null };
function show(o: Opts): string { return `${o.kind}:${o.size}:${o.max ?? -1}`; }
const D = { kind: "q", size: 9.5, max: 4 } as const;
export function f1(): string { return show({ kind: "q", size: 9, max: null }) + show({ ...D }); }
export function f2(): string { return show({ kind: "q", size: 9, max: 3 } as const); }
const N = ["a", "b"] as const;
function g(xs: readonly string[]): string { return xs.join("/"); }
export function f3(): string { return g([...N]) + g([...N, "z"]) + g(["q", "w"] as const); }
const NL = [1, null, 3] as const;
export function f4(): i64 { return NL[0] + (NL[1] ?? 40) + NL[2]; }
export function f5(i: i64): i64 { return NL[i] ?? 100; }
export function f6(s: string): string { const m = ["a", s, "c"] as const; const k: "a" = m[0]; return k + m[1] + m[2]; }
const T = [["a", 1 > 0 ? "x" : "y"]] as const;
const P = [["a", "1"], ["b", "2"]] as const;
export function f7(): string { let s = ""; for (const [k, v] of P) s += k + v; return s; }
export function f8(): string { const more = [...NL, 5] as const; const t = [...N, "k"] as const; return `${more.length} ${more[3]} ${t[2]}`; }
export function f9(s: string): string { const a = [s, "b"] as const; const b = [...N, ...a] as const; return b[0] + b[2] + b[3]; }
function nums(xs: (i64 | null)[]): i64 { return xs.length; }
export function f10(): i64 { const xs = [1, 2]; return nums([...xs, null]) + nums([...xs]); }
const F = [true, false] as const;
export function f11(): string { return `${F[0]} ${F[1]}` + F.map((x) => (x ? "t" : "f")).join(""); }
const E = [{ on: true, n: 1.5, t: ["a"] }, { on: false, n: 2, t: ["b", "c"] }] as const;
export function f12(): string { let s = ""; for (const e of E) s += `${e.on}${e.n}${e.t.length}${e.t.join("")}`; return s; }
type W = { readonly a: string | null; readonly b: boolean | null; readonly xs: readonly (string | null)[] };
function w(x: W): string { return `${x.a ?? "-"}${x.b ?? false}${x.xs.length}${x.xs[0] ?? "+"}`; }
export function f13(): string { return w({ a: "q", b: true, xs: ["z"] } as const) + w({ a: null, b: null, xs: [null, "p"] } as const); }
