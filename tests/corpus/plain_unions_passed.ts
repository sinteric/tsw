type V = string | i64;
function show(v: V): string {
  return typeof v === "string" ? `s${v}` : `n${v + 1}`;
}

function opt(v: string | null): string {
  return v ?? "none";
}

function give(v: V): string {
  return `${v}`;
}

function pick(a: V, b: V | null): i64 {
  return `${a}` < `${b ?? ""}` ? -1 : 1;
}

type Size = "a" | "b";
const SIZES: readonly Size[] = ["a", "b"];
function up(s: string): string {
  return s.toUpperCase();
}

function twice(f: (s: string) => V): string {
  return show(f("x")) + show(f("y"));
}

export function methods(n: i64): string {
  const local = (x: V): string => show(x) + "!";
  const fv = n > 1 ? (x: V): string => show(x) : local;
  return [
    ["a", "b"].map(show).join(),
    [1, n].map(show).join(),
    ["q"].map(opt).join(),
    SIZES.map(up).join(),
    SIZES.map(show).join(),
    ["a"].map(local).join(),
    [n].map(fv).join(),
    ["z", "c"].sort(pick).join(),
    [n, 2].map((x: V) => give(x)).join(),
    twice(give),
    twice((s) => s.length),
    ["a", "bb"].filter((x: V | null) => x !== "a").join(),
  ].join(" ");
}

export function values(n: i64): string {
  const g: (x: string) => V = give;
  const h: (x: i64) => string | null = show;
  return `${g("a")}${h(n) ?? "-"}`;
}

type N = { readonly name: string };
class Spot {
  readonly at: i64 = 1;
}

type Wide = string | i64 | N | Spot | null;
const NAMED: N = { name: "c" };
const PARTS: readonly (string | i64 | N | null)[] = ["one", NAMED, null, 2];
type Q = string | i64 | N | null;
const O: readonly (N | null)[] = [NAMED, null];
type R = N | Spot | null;
function told(p: Wide): string {
  return p === null ? "-" : p instanceof Spot ? "spot" : typeof p === "object" ? p.name : `${p}`;
}

function tell(p: Q): string {
  return p === null ? "-" : typeof p === "object" ? p.name : `${p}`;
}

function tale(p: R): string {
  return p === null ? "-" : p instanceof Spot ? "spot" : p.name;
}

function txt(p: string | i64): string {
  return `${p}`;
}

export function constants(n: i64): string {
  const a = O.map((x) => tale(x)).join();
  const b = PARTS.map((x) => told(x)).join();
  const c = PARTS.map(tell).join();
  const w = ["a", "b"].map((x) => txt(x)).join();
  return told(NAMED) + a + b + c + w;
}
