class Spot {
  constructor(readonly n: i64) {}
}
class Dot {
  readonly x: i64 = 1;
}
export function all(n: i64): string {
  const spot = new Spot(n);
  const dot = new Dot();
  const list: unknown[] = [1];
  const us: unknown[] = ["a", n, n > 1, list, spot, null, toDecimal(2), dot];
  const a: string | null = n > 1 ? "a" : null;
  const b: i64 | null = n > 0 ? n : null;
  const b2: number | null = n > 0 ? toF64(n) : null;
  const c: boolean | null = n > 0 ? n > 1 : null;
  const d: unknown[] | null = n > 0 ? list : null;
  const e: Spot | null = n > 0 ? spot : null;
  const f: string | Spot | null = n > 1 ? "a" : n > 0 ? spot : null;
  const g: Dot | null = n > 0 ? dot : null;
  return us
    .map((u) =>
      [u === a, u === b2, c === u, u !== d, u === e, f === u, u === g]
        .map((x) => (x ? "1" : "0"))
        .join(""),
    )
    .join();
}
export function weird(n: i64): string {
  const u: unknown = n > 0 ? new Spot(n) : null;
  const s: Spot | null = n > 0 ? new Spot(n) : null;
  if (u === s) return "both null";
  return u === null ? "no" : "yes";
}

function isGaps(x: unknown): x is readonly (string | null)[] | null {
  return x === null || (Array.isArray(x) && x.every((y) => y === null || typeof y === "string"));
}
export function kept(n: i64): string {
  const v: unknown = n > 1 ? ["a"] : null;
  if (!isGaps(v)) return "no";
  const m: unknown = v;
  return m === v ? "same" : "other";
}
export function chosen(n: i64): string {
  const v: unknown = n > 1 ? ["a"] : null;
  const m: unknown = isGaps(v) ? v : ["else"];
  if (!isGaps(v)) return "no";
  return m === v ? "same" : "other";
}
export function firskept(n: i64): string {
  const v: unknown = n > 1 ? ["a"] : null;
  const m: unknown = v;
  if (!isGaps(v)) return "no";
  return m === v ? "same" : "other";
}
