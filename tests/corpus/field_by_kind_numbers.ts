type P = { a: i64; b: f64 };
export function f(n: i64): number { const p: P = { a: n, b: 1.5 }; const k: keyof P = n % 2 === 0 ? "a" : "b"; return p[k] * 2; }
type S = { unit: "px"; of: i64 } | { unit: "em"; of: f64 };
export function g(n: i64): number { const s: S = n % 2 === 0 ? { unit: "px", of: n } : { unit: "em", of: 0.5 }; return s.of / 2 + s["of"]; }
