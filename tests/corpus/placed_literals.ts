type A = "x" | "y";
type Row = { kind: A; n: number; note?: string };
type Un = { type: "p"; id: string } | { type: "q" };
class Store<T> { constructor(readonly all: T[]) {} }
function all<T>(x: T[]): T[] { return x; }
function pair<K, V>(k: K, v: V): { k: K; v: V } { return { k, v }; }
function listed<T>(...xs: T[]): T[] { return xs; }
function one<T>(x: T): T { return x; }
function box<T>(x: T[]): { xs: T[] } { return { xs: x }; }

const GRANTS: Record<A, ReadonlySet<Un["type"]>> = { x: new Set(["p"]), y: new Set(["p", "q"]) };
const STEPS: Set<1 | 2 | 3> = new Set([1, 3]);

export function placed(n: i64): string {
  const a: Row[] = all([{ kind: "x", n: 1 }]);
  const b: Set<Row> = new Set([{ kind: "x", n: 1 }, { kind: "y", n: 1.5, note: "a" }]);
  const c: Set<string | null> = new Set(["a"]);
  const d: Set<number> = new Set([1, 2]);
  const e: Map<string, A[]> = new Map([["a", ["x"]]]);
  const f: Store<A> = new Store(["x"]);
  const g: { k: A; v: 1 | 2 } = pair("x", 2);
  const h: A[] = listed("x", "y");
  const i: Un[] = all([{ type: "p", id: "1" }, { type: "q" }]);
  const j: Set<Un> = new Set([{ type: "q" }]);
  const k: { ok: A[] } = { ok: all(["y"]) };
  const l: Record<A, Set<A>> = { x: new Set(["y"]), y: new Set(["x", "y"]) };
  const m: Map<A, Set<A>> = new Map([["x", new Set(["y"])]]);
  const o: Set<A>[] = [new Set(["y"]), new Set()];
  return `${a.length}${b.size}${c.size}${d.size}${e.size}${f.all.length}${g.k}${h.join()}${i.length}${j.size}${k.ok.join()}${l.x.size}${m.get("x")?.has("y") ?? false}${o.length}`;
}

export function named(n: i64): string {
const a: A = one("x");
const b: A[] = all(["x"]);
const c: { xs: A[] } = box(["x", "y"]);
const d: Map<A, i64> = new Map([["x", 1]]);
const e: Set<A> = new Set(["x"]);
const g: A[] = Array.from(["x"]);
const h: Map<i64, A> = new Map([[1, "x"], [2, "y"]]);
const i: Set<1 | 2> = new Set([1]);

  return `${a}${b.join()}${c.xs.join()}${d.size}${e.size}${g.join()}${h.size}${i.size}`;
}

export function granted(n: i64): string {
  const who: A = n > 2 ? "x" : "y";
  return `${GRANTS[who].has("q")}${STEPS.has(2)}${[...STEPS].join()}`;
}
