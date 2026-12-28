function none(): Record<string, i64> {
  return { a: 1 };
}
function one(xs: string[]): Set<string> {
  return new Set(xs.map((x) => x + "!"));
}
function two(xs: string[]): Map<string, i64> {
  return new Map(xs.map((x) => [x, 3] as const));
}
const R = none();
const S = one(["a"]);
const M = two(["q"]);
const E: Record<string, i64> = {};
const K = new Set<string>();
const C = new Set(new Set(["z"]));
export function sets(): string {
  return `${R["a"] ?? 0} ${[...S].join()} ${M.get("q") ?? 0} ${Object.keys(E).length} ${K.size} ${C.has("z")}`;
}
interface Shape {
  area(): number;
  name(): string;
}
class Sq implements Shape {
  constructor(readonly side: number) {}
  area() {
    return this.side * this.side;
  }
  name() {
    return `sq${this.twice()}`;
  }
  twice() {
    return this.side * 2;
  }
}
function mk(): Shape {
  return new Sq(3);
}
const SQUARE: Shape = new Sq(3);
export function area(): string {
  return SQUARE.name() + mk().name();
}
class Bad extends Error {
  constructor(readonly code: i64) {
    super(`bad ${code}`);
    this.name = "Bad";
  }
}
function trouble(far: boolean): Error {
  return far ? new RangeError("far") : new Bad(4);
}
const FAR = trouble(true);
const NEAR = trouble(false);
export function told(k: i64): string {
  const e = k > 1 ? FAR : NEAR;
  return `${e.name} ${e.message} ${e === FAR} ${e instanceof Bad ? e.code : 0} ${FAR instanceof RangeError}`;
}
const PLANS = {
  free: { price: 0, seats: 1 },
  pro: { price: 9.5, seats: 5 },
  team: { price: 20, seats: 9 },
} as const;
const ROWS = Object.values(PLANS);
const HALVES = ROWS.map((r) => r.price / 2);
export function rows(k: i64): string {
  let out = "";
  for (const r of ROWS) out += `${r.price / 2} `;
  return `${out}${HALVES[k] ?? -1} ${ROWS[k]?.seats ?? 0}`;
}
type Part =
  | string
  | i64
  | { kind: "a"; at: [i64, string] }
  | { kind: "b" }
  | i64[]
  | ((n: i64) => i64)
  | null;
function parts(): Part[] {
  return ["x", 4, { kind: "a", at: [1, "q"] }, { kind: "b" }, [1, 2], (n) => n + 1, null];
}
const PARTS = parts();
function either(k: i64): string | Map<string, i64> {
  return k > 0 ? new Map([["a", k]]) : "no";
}
const KEYS = either(1);
const NONE = either(0);
function shown(x: Part): string {
  if (x === null) return "null";
  if (typeof x === "string") return x;
  if (typeof x === "number") return `${x + 1}`;
  if (typeof x === "function") return `${x(4)}`;
  if (Array.isArray(x)) return x.join("+");
  return x.kind === "a" ? `${x.at[0]}${x.at[1]}` : x.kind;
}
export function kinds(k: i64): string {
  const keys = typeof KEYS === "string" ? -1 : (KEYS.get("a") ?? 0) + k;
  return `${PARTS.map(shown).join()} ${keys} ${typeof NONE === "string" ? NONE : NONE.size}`;
}
