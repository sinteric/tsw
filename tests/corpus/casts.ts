type Size = "s" | "m" | "l";
type Cell = string | i64 | null;
type Shape = { kind: "dot"; x: i64 } | { kind: "line"; x: i64; to: i64 } | { kind: "gap" };
class Box {
  n: i64;
  constructor(n: i64) {
    this.n = n;
  }
}
class NotFound extends Error {}
type Any = Box | string | readonly i64[] | (() => i64) | null;

function cells(n: i64): Cell[] {
  return ["a", n, null, "l"];
}
function anys(n: i64): Any[] {
  return [new Box(n), "m", [n, 1], () => n * 2, null];
}
function shapes(n: i64): Shape[] {
  return [{ kind: "dot", x: n }, { kind: "line", x: 1, to: n }, { kind: "gap" }];
}

export function text(n: i64): string {
  const all = cells(n);
  const v = all[n] ?? null;
  return (v as string).toUpperCase();
}
export function whole(n: i64): i64 {
  const v: Cell = cells(n)[n] ?? null;
  return (v as i64) + 1;
}
export function size(n: i64): string {
  const v = `${["s", "m", "x", "l"][n] ?? "l"}`;
  const s = v as Size;
  return s === "s" ? "small" : s;
}
export function part(n: i64): string {
  const v: Cell = cells(n)[n] ?? null;
  const s = v as Size;
  const t = v as Size | null;
  return `${s}${t ?? "-"}`;
}
export function maybe(n: i64): string {
  const v: Cell = cells(n)[n] ?? null;
  const t = v as string | null;
  const u = v as i64 | null;
  return `${t ?? "-"}${u ?? 0}`;
}
export function kind(n: i64): i64 {
  const v = shapes(n)[n]!;
  const x = v as { kind: "line"; x: i64; to: i64 };
  return x.to + x.x;
}
export function kinds(n: i64): i64 {
  const v = shapes(n)[n]!;
  return (v as { kind: "dot"; x: i64 } | { kind: "line"; x: i64; to: i64 }).x;
}
export function boxes(n: i64): i64 {
  const v = anys(n)[n] ?? null;
  return (v as Box).n;
}
export function lists(n: i64): i64 {
  const v = anys(n)[n] ?? null;
  return (
    (v as readonly i64[]).length + (typeof (v as string | readonly i64[]) === "string" ? 0 : 1)
  );
}
export function calls(n: i64): i64 {
  const v = anys(n)[n] ?? null;
  return (v as () => i64)();
}
export function wide(n: i64): string {
  const a = n as number;
  const b = [] as string[];
  b.push("z");
  const c = "s" as Size;
  const d = { kind: "dot", x: n } as Shape;
  const e = null as string | null;
  const f = 3 as number;
  return `${a / 2}${b.join()}${c}${d.kind}${e ?? "none"}${f / 2}${(1 as i64) + n}`;
}
export function level(n: i64): string {
  const l = n as 1 | 2 | 3;
  switch (l) {
    case 1:
      return "one";
    case 2:
      return "two";
    case 3:
      return "three";
  }
}
export function found(n: i64): string {
  try {
    if (n > 1) throw new NotFound("nothing");
    throw new Error("other");
  } catch (e) {
    return (e as Error).message + (e as NotFound).name;
  }
}
export function flag(n: i64): boolean {
  return (n > 1) as true;
}
