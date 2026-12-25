class Box { v: i64 | null = 3; set(n: i64): void { if (n > 3) throw new Error("set"); this.v = null; } }
export function f(n: i64): i64 {
  const b = new Box();
  if (b.v === null) return 0;
  try { b.set(n); b.v = 4; } catch { return b.v ?? -1; }
  return b.v;
}
class Q extends Error { readonly why: string; private n: i64 = 2; constructor(why: string, cause: string = "c") { const t = why + cause; super(t); this.why = why; } num(): i64 { return this.n; } }
class R extends Q { constructor() { super("r"); } }
class S extends Q {}
export function q(n: i64): string {
  const e = n > 2 ? new Q("a") : new Q("b", "d");
  const r = new R();
  const s: Q = new S("z", "y");
  s.message = "changed";
  return `${e} ${e.why} ${e.num()} ${r} ${r.num()} ${s} ${s instanceof S} ${s instanceof R}`;
}
export function list(n: i64): string {
  const es: Error[] = [new Error("1"), new R(), new S("q")];
  let out = "";
  for (const e of es) out += e instanceof Q ? e.why + `${e.num()}` : e.message;
  return out;
}
export function unk(n: i64): string {
  let last: unknown = new Error("zero");
  try { if (n > 1) throw new R(); } catch (e) { last = e; }
  return last instanceof R ? last.why : `${last}`;
}
function describe(e: unknown): string { return e instanceof Error ? e.message : String(e); }
export function d(n: i64): string { try { if (n > 0) throw new S(`${n}`); return "-"; } catch (e) { return describe(e); } }
