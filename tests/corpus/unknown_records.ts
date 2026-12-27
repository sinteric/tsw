type S = "a" | "b";
export function fromMap(n: i64): string { const m = new Map<string, i64>([["a", n]]); const x: unknown = { ...Object.fromEntries(m) }; return JSON.stringify(x); }
export function fromRecord(n: i64): string { const m: Record<string, i64> = { a: n }; const x: unknown = { ...m }; return JSON.stringify(x); }
export function fromKeyed(n: i64): string { const m: Record<S, i64> = { a: n, b: 2 }; const x: unknown = { ...m }; return JSON.stringify(x); }
export function fromPartial(n: i64): string { const m: Partial<Record<S, i64>> = { a: n }; const x: unknown = { ...m }; return JSON.stringify(x); }
export function intoOthers(n: i64): string {
  const m: Record<string, i64> = { "2": n, b: 3, "1": 4 };
  const x: Record<string, number> = { a: 1.5, ...m, z: 2 };
  const y: Record<string, string | i64> = { ...m, q: "s" };
  return JSON.stringify(x) + JSON.stringify(y);
}
const BASE: Record<string, i64> = { a: 1 };
export function overConstants(n: i64): string { const x: Record<string, unknown> = { ...BASE, b: n, ...BASE }; return JSON.stringify(x); }
export function severalKinds(n: i64): string {
  const m: Record<string, string | i64 | null> = { a: n, b: "t", c: null };
  const x: unknown = { ...m };
  const y: Record<string, unknown> = { ...m, k: 1 };
  return JSON.stringify(x) + JSON.stringify(y);
}
export function partsOfOne(n: i64): string {
  const z: string | i64 = n > 100 ? "a" : n;
  const x: unknown = z;
  const l: (string | i64)[] = ["a", n];
  const u: unknown = [...l];
  const second: unknown = Array.isArray(u) ? u[1] ?? null : null;
  return (typeof x === "number" ? String(x + 0.5) : "no") + (typeof second === "number" ? String(second / 2) : "no") + JSON.stringify(x);
}
