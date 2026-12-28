type Shape = { kind: "circle"; r: number } | { kind: "square"; w: number };
type Size = "s" | "m";
function area(s: Shape): number {
  switch (s.kind) {
    case "circle": return s.r * 3;
    case "square": return s.w * s.w;
    default: {
      const never: never = s;
      return never;
    }
  }
}
function name(s: Size): string {
  switch (s) {
    case "s": return "small";
    case "m": return "medium";
    default: {
      const _exhaustive: never = s;
      throw new Error(`unknown size: ${_exhaustive}`);
    }
  }
}
function word(s: Shape): string {
  if (s.kind === "circle") return "c";
  if (s.kind === "square") return "s";
  s satisfies never;
  return "?";
}
function word2(s: Shape): string {
  if (s.kind === "circle") return "c";
  else if (s.kind === "square") return "s";
  return s satisfies never;
}
function log(s: Size): void {
  let out = "";
  switch (s) {
    case "s": out = "a"; break;
    case "m": out = "b"; break;
    default: const x: never = s;
  }
}
function fail(x: never): never {
  throw new Error(`no case for ${x}`);
}
type Got = { ok: true; value: number } | { ok: false; why: string };
export function f(n: number, big: boolean): string {
  log("s");
  const s: Shape = big ? { kind: "circle", r: n } : { kind: "square", w: n };
  return `${area(s)} ${name(big ? "s" : "m")} ${word(s)}${word2(s)}`;
}
export function g(n: number): string {
  const got: Got = n > 1 ? { ok: true, value: n } : { ok: false, why: "small" };
  if (got.ok) return `${got.value}`;
  if (!got.ok) return got.why;
  const x: never = got;
  return x;
}
export function h(n: number): string {
  const s: Shape | null = n > 2 ? null : n > 1 ? { kind: "circle", r: n } : { kind: "square", w: n };
  if (s === null) return "none";
  if (s.kind === "circle") return `${s.r}`;
  else if (s.kind === "square") return `${s.w} wide`;
  else return s satisfies never;
}
export function i(n: number): string {
  const s: Shape = n > 1 ? { kind: "circle", r: n } : { kind: "square", w: n };
  switch (s.kind) {
    case "circle": return "round";
    case "square": return "flat";
    default: return fail(s);
  }
}
export function j(n: number): number {
  const s: Shape = n > 1 ? { kind: "circle", r: n } : { kind: "square", w: n };
  let t = 0;
  if (s.kind === "circle") { t = s.r; } else if (s.kind === "square") { t = s.w * 2; } else { s satisfies never; }
  return t;
}
