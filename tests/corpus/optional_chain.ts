type Edge = { n: i64; name: string; next: Edge | null; tag: string | null; f: ((n: i64) => i64) | null };
type Shape = { kind: "dot"; at: i64 } | { kind: "line"; len: f64 };
type Holder = { shape: Shape | null; xs: i64[] | null };
class Coupon {
  pct: i64;
  constructor(pct: i64) { this.pct = pct; }
  off(n: i64): i64 { return n - this.pct; }
  me(b: boolean): Coupon | null { return b ? this : null; }
}
function edge(n: i64): Edge | null {
  if (n === 0) { return null; }
  return { n, name: `e${n}`, next: edge(n - 1), tag: n % 2 === 0 ? "even" : null, f: n > 1 ? (k) => k * n : null };
}
export function depth(n: i64): i64 {
  const e = edge(n);
  return e?.next?.next?.n ?? -1;
}
export function text(n: i64): string {
  const e = edge(n);
  return `${e?.name ?? "none"} ${e?.next?.tag ?? "no tag"} ${e?.next?.name.length ?? 9} ${e?.tag?.toUpperCase() ?? "-"}`;
}
export function narrowed(n: i64): i64 {
  const e = edge(n);
  if (e?.name === "e3") { return e.n; }
  if (e?.next?.tag != null) { return e.next.tag.length + e.next.n; }
  if (e?.next != null) { return e.next.n * 100; }
  return e == null ? -5 : -6;
}
export function calls(n: i64): i64 {
  const e = edge(n);
  const c = n > 2 ? new Coupon(n) : null;
  return (e?.f?.(7) ?? 1) * 1000 + (c?.off(100) ?? 2) + (c?.me(n > 3)?.pct ?? 50);
}
export function shapes(n: i64): f64 {
  const h: Holder | null = n === 0 ? null : { shape: n === 1 ? null : n === 2 ? { kind: "dot", at: 4 } : { kind: "line", len: 2.5 }, xs: n > 1 ? [n, 2, 3] : null };
  if (h?.shape?.kind === "line") { return h.shape.len; }
  switch (h?.shape?.kind) {
    case "dot": return h.shape.at + 0.25;
    default: break;
  }
  return h?.xs?.[0] ?? -1.5;
}
export function at(n: i64): i64 {
  const h: Holder | null = n === 0 ? null : { shape: null, xs: n > 1 ? [n, 2, 3] : null };
  const got = h?.xs?.[1];
  if (got != null) { return got; }
  return h?.xs?.map((x) => x + 1).length ?? -1;
}
export function guard(n: i64): i64 {
  const h: Holder | null = n === 0 ? null : { shape: n > 1 ? { kind: "dot", at: n } : null, xs: null };
  if (h?.shape?.kind !== "dot") { return -1; }
  return h.shape.at;
}
export function wait(n: i64): boolean {
  const e = edge(n);
  const same = e?.n === edge(2)?.n;
  return same || !e?.next;
}
