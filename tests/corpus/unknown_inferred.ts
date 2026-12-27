export function notNullPlaces(n: i64): string {
  const x: unknown = n;
  if (x === null) return "";
  const y = x;
  const o = { y, z: x };
  const l = [y, y];
  const m = [x].map((q) => q);
  const id = <T>(t: T): T[] => [t];
  const g = id(x);
  const get = () => x;
  const h = get();
  const t = n > 0 ? x : "none";
  const t2 = n > 0 ? x : null;
  const e = new Map([["a", x]]);
  let w = n > 1 ? x : "b";
  w = "c";
  const r: unknown = o.y;
  const ls: readonly unknown[] = l;
  const p: { y: unknown } = o;
  const mm: Map<string, unknown> = e;
  return shown({ y: o.y, z: o.z }) + shown(l) + shown(m) + shown(g) + String(h) + String(t) + String(t2) + String(e.get("a") ?? null) + String(w) + String(r) + `${ls.length} ${p.y} ${mm.size}`;
}
function back(x: unknown) { if (x === null) { return "none"; } return x; }
function back2(x: unknown) { if (x === null) { return null; } return x; }
function back3(x: unknown) { if (x === null) { throw new Error("a"); } return x; }
export function inferredResults(n: i64): string {
  const q = back(n), r = back2(n), s = back3(n);
  const l = [q, r, s];
  const o = { q, r, s };
  return shown({ q: o.q, r: o.r, s: o.s }) + `${l.length}`;
}
function shown(x: unknown): string { return JSON.stringify(x); }
