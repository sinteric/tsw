type Row = { id: string; n: i64 };
type Res = { kind: "ok"; row: Row } | { kind: "err"; why: string };
function find(rows: Row[], id: string) { return rows.find((r) => r.id === id); }
function firsts(rows: Row[]) { if (rows.length === 0) return []; return rows.map((r) => r.id); }
function ok(row: Row): Res { return { kind: "ok", row }; }
function state(n: i64) { return n > 2 ? "open" : "closed"; }
function opt(n: i64) { if (n === 1) return n; if (n === 2) return null; return 5; }
async function load(n: i64) { const v = await loadNum(n); return v * 2; }
async function chain(n: i64) { const v = await load(n); const w = await load(v); return `${v}/${w}`; }
declare function loadNum(n: i64): Promise<i64>;
export async function top(n: i64) { return await chain(n); }
export async function top2(n: i64) { await load(n); }
export function t1(n: i64) { const rows: Row[] = [{ id: "a", n }, { id: "b", n: 2 }]; const r = find(rows, "b"); return r ? r.n + 1 : 0; }
export function t2(n: i64) { return firsts(n > 1 ? [{ id: "a", n }] : []).length; }
export function t3(n: i64) { const s = state(n); return s === "open"; }
export function t4(n: i64) { return opt(n); }
export function t5(n: i64) { return opt(n) ?? -1; }
export function t6(n: i64) { const f = (x: i64) => { const g = opt(x); return g; }; return f(n) ?? 9; }
export function t7(n: i64) { const fs: ((x: i64) => i64 | null)[] = [opt, (x) => x]; let s = 0; for (const f of fs) { s += f(n) ?? 100; } return s; }
export function t8(n: f64) { const h = halve(n); return h; }
const halve = (n: f64) => n / 2;
