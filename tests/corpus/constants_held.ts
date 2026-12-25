type Mode = "dark" | "light";
type Row = { name: string; n: i64; m: Mode; d: decimal; o: string | null; k: i64 | null; tags: string[]; b: boolean; f: number };
const DAY = 24 * 60 * 60;
const NAMES = ["sun", "mon", "가나"];
const MODES: Mode[] = ["dark", "light", "dark"];
const BASE: Row = { name: "a", n: DAY * 2 + 1, m: "light", d: decimal("1.25"), o: null, k: 4, tags: ["x", `y${1}`], b: true, f: 0.5 * 3 };
const ROWS: Row[] = [BASE, { ...BASE, name: "b", k: null, o: "q", n: -7 }];
const MORE = [...ROWS, BASE];
const SMALL: u8[] = [1, 2, 255];
const MAYBE: (i64 | null)[] = [1, null, 3];
const NEST = { a: { b: [1.5, 2.5] }, c: ["p"] };
const COND = { x: DAY > 5 ? 1 : 2 };
const NONE: string[] = [];
export function a(i: i64): string { return NAMES[i] ?? "none"; }
export function b(i: i64): string { const r = MORE[i]; if (r === null) { return "-"; } return `${r.name} ${r.n} ${r.m} ${r.d} ${r.o ?? "null"} ${r.k ?? 0} ${r.tags.join("+")} ${r.b} ${r.f}`; }
export function c(i: i64): string { let s = ""; for (const m of MODES) { s += m; } return s + (MODES[i] ?? "z") + `${NONE.length}`; }
export function d(i: i64): i64 { return toI64(SMALL[i] ?? 0) + (MAYBE[i] ?? 100) + COND.x; }
export function e(i: i64): number { return (NEST.a.b[i] ?? 9.5) + BASE.f; }
export function f(): string { const t = [...NAMES, "z"]; t.push("w"); const r = { ...BASE, n: 1 }; return t.join() + `${r.n}`; }
const BIG = DAY > 100000;
const PICKED = {
  s: DAY >= 86400 ? "day" : "short",
  n: BASE.k ?? 7,
  o: BASE.o ?? "none",
  p: BASE.o === null && BASE.name === "a" ? [1, 2] : [3],
  q: !(BASE.f < 1) || BIG,
  r: BASE.k !== null,
  t: BIG ? 1.5 : -2,
  u: 0.1 + 0.2 === 0.3,
};
export function g(): string {
  return `${PICKED.s} ${PICKED.n} ${PICKED.o} ${PICKED.p.length} ${PICKED.q} ${PICKED.r} ${PICKED.t} ${PICKED.u}`;
}
const SMALLEST: f32 = 0.1;
const PRICE = decimal("-0.050");
const TEXTS = {
  a: `${DAY}/${BASE.f}/${1e21}/${1e-7}/${-0.000001}/${123456789012345680000.5}`,
  b: `${SMALLEST} ${PRICE} ${decimal("12")} ${DAY > 1}` + "!" + BASE.name,
};
export function h(): string { return TEXTS.a + TEXTS.b; }
const BYTE: u8 = 200;
const SMALL_I: i8 = -7;
const BITS = {
  a: -7 % 3, b: toI64(6) & 3, c: 6 | toI64(1), d: toI64(-6) ^ 3, e: toI64(3) << 4, f: toI64(-33) >> 2, g: ~toI64(5),
  h: ~BYTE, i: SMALL_I >> 1, j: "가" < "나", k: "b" <= "a", l: "\u{1F600}" < "\uFFFD",
};
export function k(): string {
  return `${BITS.a} ${BITS.b} ${BITS.c} ${BITS.d} ${BITS.e} ${BITS.f} ${BITS.g} ${BITS.h} ${BITS.i} ${BITS.j} ${BITS.k} ${BITS.l}`;
}
const MIXED = {
  a: 1 / 4, b: 3 * 0.5, c: 7.5 % 2, d: -7 % 2.5, e: toU8(255.9), f: toF32(0.1), g: toF64(9007199254740993),
  h: toI64(-1.5), i: 2 > 1.5, j: [1, 2.5, 3], k: { x: 1, y: 0.5 },
};
export function mixed(): string {
  let sum = 0;
  for (const x of MIXED.j) { sum += x; }
  return `${MIXED.a} ${MIXED.b} ${MIXED.c} ${MIXED.d} ${MIXED.e} ${MIXED.f} ${MIXED.g} ${MIXED.h} ${MIXED.i} ${sum} ${MIXED.k.x + MIXED.k.y}`;
}
