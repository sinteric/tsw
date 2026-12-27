type Size = "s" | "m" | 2 | 3;
class P { constructor(readonly v: unknown) {} get w(): unknown { return this.v; } }
type Box = { v?: unknown; readonly k: unknown };
function both(x: unknown): x is Size { return x === "s" || x === "m" || x === 2 || x === 3; }
export function joinedKinds(n: i64): string {
  const xs: unknown[] = ["s", 2, 4, "q", null, true, n];
  let out = "";
  for (const x of xs) {
    if (both(x)) { out += typeof x === "string" ? `t${x}` : `n${x + 1}`; }
    try { out += String((x as string | number | null) ?? "-") ; } finally { out += "."; }
    if (n < 5) { break; }
  }
  return out;
}
export function missingParts(n: i64): string {
  let x: unknown = n;
  x ??= "was null";
  const p = new P(x);
  const q: P | null = n > 0 ? p : null;
  const v = q?.v;
  const w = q?.w ?? "none";
  const bx: Box = { k: [n, "a"] };
  bx.v = v ?? null;
  bx.v ??= { deep: true };
  const { k, v: vv = "dflt" } = bx;
  return String(v ?? "gone") + String(w) + String(k) + String(vv);
}
export function functions(n: i64): string {
  const f = (x: unknown, ...rest: unknown[]): string => String(x) + rest.map((y) => String(y)).join("-");
  const g: (x: string) => unknown = (s) => s + "!";
  const h: (x: string | i64) => string = (x) => f(x);
  return f(1) + f("a", 2, null, [3]) + String(g("z")) + h("k") + h(n).slice(0) + f(0, ...[1, "a"], null);
}
export function mapsAndRecords(n: i64): string {
  const m = new Map<string, unknown>();
  m.set("a", n).set("b", null).set("c", [1]);
  const o: Record<string, unknown> = Object.fromEntries(m);
  const e: [string, unknown][] = [["x", 1], ["y", "z"]];
  const r: Record<string, unknown> = Object.fromEntries(e);
  const u: unknown = o;
  return JSON.stringify(o) + JSON.stringify(r) + shown({ u, at: m.get("a") ?? null }) + JSON.stringify(u);
}
export function caughtAgain(n: i64): string {
  try {
    try {
      throw new Error("in");
    } catch (e) {
      const e2: unknown = { a: 1, b: e instanceof Error ? e.message : "" };
      return JSON.stringify(e2) + String(e2);
    }
  } finally {
    n += 1;
  }
}
export function thrownUnknown(n: i64): string {
  try {
    const x: unknown = n > 2 ? new TypeError("t") : new Error("e");
    throw x;
  } catch (e) {
    console.log(e instanceof TypeError ? "type" : "other", String(e));
    const cause: unknown = e;
    return cause instanceof Error ? cause.name : "?";
  }
}
function* gen(n: i64): Generator<unknown> { yield n; yield "a"; yield null; yield [n]; }
export function generated(n: i64): string { let o = ""; for (const x of gen(n)) { o += String(x); } return o + [...gen(n)].length.toString(); }
export function tuples(n: i64): string {
  const t: [unknown, string] = [n, "a"];
  const [x, y] = t;
  const s = new Set<string>(); s.add("a");
  const l: unknown = [...s];
  const z: unknown = n > 1 ? 1.5 : n > 0 ? "a" : [n];
  const flat = [[1, "a"], [null]] as unknown[][];
  return String(x) + y + String(l) + String(z) + flat.map((q) => q.length).join();
}
export function mixedLiterals(n: i64): string {
  const x: unknown = n % 2 === 0 ? 3 : "m";
  const y = x as Size;
  const z = x as "m" | number;
  if (typeof y === "string") return "text" + String(z);
  switch (y) { case 2: return "two"; case 3: return "three" + String(z); }
}
async function later(x: unknown): Promise<unknown> { return [x]; }
export async function awaited(n: i64): Promise<string> { const [a, b] = await Promise.all([later(n), later("b")]); const xs = await Promise.all([1, 2].map((q) => later(q))); return String(a) + String(b) + shown(xs); }
export function numbers(n: i64): string {
  const x: unknown = -0; const y: unknown = NaN; const z: unknown = 1e21; const big: unknown = 9007199254740991;
  return `${x} ${y} ${z} ${big} ${x === 0} ${shown([x, y, z, big])}`;
}
function shown(x: unknown): string { return JSON.stringify(x); }
