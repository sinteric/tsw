type Row = { id: string; after?: string[]; note?: string; size: number; kind?: "a" | "b"; at?: Temporal.PlainDate; deep: { x: i64 } | null };
type Style = { bold?: boolean; size?: i64 };
function show(r: Row): string {
  return [r.id, r.after?.join("+") ?? "-", r.note ?? "-", `${r.size}`, r.kind ?? "-", r.at?.toString() ?? "-", r.deep === null ? "null" : `${r.deep.x}`].join(",");
}
function pick(n: i64): { note: string; size: i64 } | null { return n > 2 ? { note: `n${n}`, size: n } : null; }
export function made(n: i64): string {
  const note = n > 1 ? "note" : "";
  const kind: string | null = n > 4 ? "k" : null;
  const rows: Row[] = [
    { id: "a", size: 0.5, deep: null, ...(n > 3 && { after: ["c"] }) },
    { id: "b", size: 1, deep: null, ...(note && { note }) },
    { id: "c", size: 1, deep: null, ...(n > 2 ? { after: [], kind: "a" } : {}) },
    { id: "d", size: 1, deep: null, ...(n > 2 ? {} : { size: 2, at: Temporal.PlainDate.from("2026-01-02") }) },
    { id: "e", size: 1, deep: null, ...(n > 2 ? null : { size: 0.25 }), ...(n > 0 && n < 9 && { deep: n > 2 ? { x: n } : null }) },
    { id: "f", size: 7, deep: null, ...pick(n) },
    { id: "g", size: 7, deep: null, note: "old", ...(kind != null && { note: kind }) },
    { id: "h", size: 7, deep: null, note: "old", ...(n > 0 && (n > 3 ? { note: "new" } : {})) },
  ];
  return rows.map(show).join("|");
}
export function plain(n: i64): string {
  const base = { id: 1, tags: ["x"] };
  const o = { ...base, ...(n > 1 && { extra: n }), ...(n > 2 && { id: 0.5 }) };
  const p = { ...(n > 1 && { a: 1, b: "b" }), c: 3 };
  const q = { ...o, ...(n > 3 ? { tags: ["y", "z"] } : null) };
  o.tags.push("w");
  return `${o.id} ${o.extra ?? -1} ${p.a ?? -1}${p.b ?? "-"}${p.c} ${q.tags.join()} ${q.id}`;
}
const BASE: Style = { size: 3 };
const WIDE: Style = { ...BASE, ...(true ? { bold: true } : null) };
export function styles(n: i64): string {
  const s: Style = { ...BASE, ...(n > 1 && { bold: n > 2 }) };
  const t: Style = { ...(n > 1 && WIDE), ...(n > 3 && BASE) };
  return `${s.bold ?? "-"}${s.size ?? -1} ${t.bold ?? "-"}${t.size ?? -1}`;
}
declare function loadNum(n: i64): Promise<i64>;
export async function later(n: i64): Promise<string> {
  const r: Row = { id: "w", size: 1, deep: null, ...(n > 1 && { note: `${await loadNum(n)}` }) };
  return show(r);
}
function keep<T extends { id: string }>(x: T, on: boolean): T { return { ...x, ...(on && { id: "kept" }) }; }
export function generic(n: i64): string { return show(keep({ id: "g", size: 1, deep: null }, n > 2)); }
type Msg = { kind: "text"; body: string; to?: string } | { kind: "ping"; n: i64 };
export function union(n: i64): string {
  const m: Msg = { kind: "text", body: "b", ...(n > 2 && { to: "you" }) };
  const all: Msg[] = [m, { kind: "ping", n }];
  return all.map((m) => (m.kind === "text" ? `${m.body}${m.to ?? "-"}` : `${m.n}`)).join();
}
