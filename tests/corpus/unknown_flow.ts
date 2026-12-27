export function lists(n: i64): string {
  const xs: unknown[] = ["b", n, null, "a"];
  const ys = xs.filter((x) => x !== null).map((x) => typeof x === "string" ? x : "?");
  const t = xs.filter((x): x is string => typeof x === "string").join("");
  const f = xs.find((x) => typeof x === "number");
  const [first, second] = xs;
  const all = [...xs, 4];
  const q = xs.concat([1, 2]).slice(1).reverse();
  let last: unknown = null;
  for (const x of q) { last = x; }
  last = xs[1] ?? "none";
  return ys.join() + t + String(f ?? "no") + String(first) + String(second) + String(all.length) + String(q.length) + String(last);
}
type Row = { id: i64; extra: unknown };
export function rows(n: i64): string {
  const rows: Row[] = [{ id: n, extra: "x" }, { id: 2, extra: null }, { id: 3, extra: { a: [1] } }];
  let out = "";
  for (const { id, extra } of rows) {
    out += String(id) + (extra === null ? "-" : String(extra));
  }
  const r: Row = { ...rows[0]!, extra: 5 };
  r.extra = "changed";
  const p: Partial<Row> = { id: 1 };
  return out + String(r.extra) + String(p.extra ?? "gone");
}
export function switchKind(n: i64): string {
  const x: unknown = n > 0 ? "a" : n;
  switch (typeof x) {
    case "string":
      return "s" + x;
    case "number":
      return "n" + String(x + 1);
    default:
      return "?";
  }
}
export function switchValue(n: i64): string {
  const x: unknown = n > 0 ? "a" : "b";
  switch (x) {
    case "a":
      return "A";
    case "b":
      return "B";
    default:
      return "?";
  }
}
export function inGenerics(n: i64): string {
  const id = <T>(x: T): T => x;
  const a = id<unknown>("q");
  const b: { v: unknown }[] = [{ v: a }];
  const m = new Map<string, unknown>([["k", 1], ["l", "two"]]);
  m.set("z", [n]);
  let s = "";
  for (const [k, v] of m) { s += k + String(v); }
  return s + String(b[0]!.v) + String(m.get("nope") ?? "none") + String(m.get("k") ?? null);
}
export function conditions(n: i64): string {
  const x: unknown = n > 1 ? { a: 1 } : [n];
  const y = Array.isArray(x) ? x.length : 0;
  const ok = typeof x === "object" && x !== null && !Array.isArray(x);
  const z = typeof x === "string" || typeof x === "number" ? "plain" : "other";
  return String(y) + String(ok) + z;
}
export function logic(n: i64): string {
  const x: unknown = n > 1 ? "v" : null;
  const y = x ?? "dflt";
  const fn = (v: unknown): v is string => typeof v === "string";
  return String(y) + (fn(x) ? x.toUpperCase() : "-") + (typeof x === "string" && x.length > 0 ? x : "e");
}
export function spread(n: i64): string {
  const x: unknown = { a: 1, b: n };
  const y: Record<string, unknown> = { ...(x as Readonly<Record<string, unknown>>), c: 3 };
  return JSON.stringify(y);
}
