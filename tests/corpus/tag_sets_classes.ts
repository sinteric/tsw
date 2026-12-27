type E = { kind: "a" | "b"; n: i64 } | { kind: "c"; s: string };
type F = { kind: "a" | "b"; n: i64; } | { kind: "c"; s: string } | { kind: "d" };
type Two = { op: "x" | "y"; v: i64 } | { op: "z" | "w"; t: string; v: i64 };
class Box { constructor(public of: E) {} }
interface Named { kind: "p" | "q"; name: string }
type G = Named | E;
function g(f: F): string { return f.kind === "a" ? "A" : f.kind === "c" ? f.s : f.kind === "d" ? "D" : `${f.n}`; }
function two(t: Two): string { return t.op === "z" || t.op === "w" ? t.t : "xy"; }
function two2(t: Two): string { switch (t.op) { case "x": return `x${t.v}`; case "z": case "w": return t.t; default: return `${t.op}${t.v}`; } }
function all(x: G): string { switch (x.kind) { case "p": case "q": return x.name; case "c": return x.s; default: return x.kind; } }
export function f(n: i64): string {
  const e: E = n % 2 === 0 ? { kind: "a", n } : { kind: "c", s: "s" };
  const b = new Box(e);
  if (b.of.kind === "a") b.of = { ...b.of, kind: "b" };
  const t: Two[] = [{ op: "x", v: 1 }, { op: "y", v: 2 }, { op: "z", t: "t", v: 3 }, { op: "w", t: "u", v: 4 }];
  const gs: G[] = [e, b.of, { kind: "q", name: "Q" }];
  return g(e) + g(b.of) + t.map(two).join() + t.map(two2).join() + gs.map(all).join() + `${t.reduce((a, x) => a + x.v, 0)}`;
}
