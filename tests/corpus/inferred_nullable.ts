type Row = { id: string; n: i64 };
function e1(n: i64) { if (n === 0) return []; if (n === 1) return null; if (n === 2) return []; return [n]; }
function e2(n: i64) { if (n === 0) return null; if (n === 1) return []; return ["a", `${n}`]; }
function keep(f: (x: i64) => i64): (x: i64) => i64 { return f; }
export function t1(n: i64) { const a = e1(n); return a ? a.length : -1; }
export function t2(n: i64) { return (e2(n) ?? ["z"]).join("-"); }
export function t3(n: i64) { const f = (x: i64) => x * 3; const g = keep(f); return g(n); }
export function t4(n: i64) { const fs = [(x: i64) => x + 1, (x: i64) => { if (x > 2) { return 0; } return x; }]; let s = 0; for (const f of fs) { s = s * 10 + f(n); } return s; }
export function t5(n: i64) { const rows = [mk("a", n)].map((r) => r.n); return rows.length; }
const mk = (id: string, n: i64): Row => ({ id, n });
export const t6 = (n: i64) => { const r = mk("q", n); return r.id + `${r.n}`; };
export const t7 = async (n: i64) => { const v = await getLater(n); return v + 1; };
const getLater = async (n: i64) => { const v = await loadNum(n); return v; };
declare function loadNum(n: i64): Promise<i64>;
