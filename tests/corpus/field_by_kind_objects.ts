type D = { k: "a"; v: { x: i64 } } | { k: "b"; v: { x: i64; y: string } } | { k: "c"; v: string[] };
export function h(d: D): i64 { if (d.k === "c") return d.v.length; return d.v.x; }
class M { k: "m" = "m"; v: string = "x"; w(): string { return this.v; } }
type U = M | { k: "o"; v: i64 };
export function u(n: i64): string { const x: U = n > 1 ? new M() : { k: "o", v: n }; const y = x.v; return `${y}`; }
