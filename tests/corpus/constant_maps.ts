type Size = "small" | "large" | "huge";
type Route = { path: string; auth: boolean };

const WORDS = [
  "",
  "a",
  "ab",
  "abc",
  "abcd",
  "abcde",
  "abcdefg",
  "abcdefgh",
  "abcdefghi",
  "abcdefghijklmnop",
  "abcdefghijklmnopq",
  "가나다라마",
];
const KNOWN = new Set(WORDS);
const STOP: ReadonlySet<string> = new Set(["the", "a", "of"]);
const PRICES = new Map<string, number>([["tea", 2], ["cake", 4.5], ["tea", 3]]);
const NUMBERS = new Map<i64, string>([
  [0, "zero"],
  [1, "one"],
  [-1, "minus one"],
  [1024, "1K"],
  [1048576, "1M"],
  [4294967296, "4G"],
  [9223372036854775807, "most"],
  [7, "seven"],
  [70, "seventy"],
  [700, "seven hundred"],
]);
const FLOATS = new Set<number>([-0, 0.5, 0 / 0, 1e300, -2]);
const TINY = new Set<i8>([toI8(-5), toI8(5), toI8(-128)]);
const SINGLE = new Map<f32, i64>([[toF32(0.1), 1], [toF32(-0.0), 2]]);
const SIZES = new Map<Size, i64>([["small", 1], ["large", 10], ["huge", 100]]);
const FLAGS = new Map<boolean, string>([[true, "on"], [false, "off"]]);
const MAYBE = new Set<string | null>([null, "x"]);
const PLACES = new Set<i64 | null>([null, 0, 3]);
const ROUTES = new Map<string, Route>([
  ["home", { path: "/", auth: false }],
  ["admin", { path: "/admin", auth: true }],
]);
const EMPTY = new Map<string, i64>();
const SHOP = { stock: new Map([["pen", 3]]), closed: new Set<i64>([0, 6]) };

function cut(n: i64): string {
  return "abcdefghijklmnopqrs".slice(0, n % 20);
}

export function known(n: i64): string {
  const out: boolean[] = [];
  for (let i = 0; i < 20; i++) out.push(KNOWN.has(cut(i)));
  out.push(KNOWN.has("가나" + "다라마"), KNOWN.has(`x${n}`));
  return `${out.map((x) => (x ? "1" : "0")).join("")} ${KNOWN.size}`;
}

export function stops(n: i64): string {
  const text = `the end of a line ${n}`;
  return text.split(" ").filter((w) => !STOP.has(w)).join(" ");
}

export function prices(): string {
  return [...PRICES].map(([k, v]) => `${k}=${v}`).join(" ");
}

export function numbers(n: i64): string {
  const near = [n, n % 10, 1024 * 1024, 1 - 2, 4294967296 * 1, 7 * 10, 7 * 100];
  return `${near.map((k) => NUMBERS.get(k) ?? "?").join(",")} ${NUMBERS.size}`;
}

export function floats(x: number): string {
  const zero = x - x;
  const nan = zero / zero;
  return `${FLOATS.has(zero)} ${FLOATS.has(-zero)} ${FLOATS.has(nan)} ${FLOATS.has(x)} ${FLOATS.has(-2)} ${FLOATS.size}`;
}

export function small(n: i64): string {
  const tiny = [toI8(n % 100), toI8(-5), toI8(5), toI8(-128), toI8(4)];
  return `${tiny.map((k) => `${TINY.has(k)}`).join(" ")} ${SINGLE.get(toF32(0.1)) ?? 0} ${SINGLE.get(toF32(0)) ?? 0}`;
}

export function kinds(n: i64): string {
  const size: Size = n % 3 === 0 ? "small" : n % 3 === 1 ? "large" : "huge";
  const place = n % 4;
  return `${SIZES.get(size) ?? 0} ${FLAGS.get(n > 5) ?? ""} ${MAYBE.has(null)} ${MAYBE.has("y")} ${PLACES.has(place)} ${PLACES.has(null)}`;
}

export function routes(n: i64): string {
  const r = ROUTES.get(n % 2 === 0 ? "home" : "admin");
  return `${r?.path ?? "none"} ${EMPTY.size} ${EMPTY.has("a")} ${SHOP.stock.get("pen") ?? 0} ${SHOP.closed.has(n % 7)}`;
}

export function copied(n: i64): string {
  const m = new Map(NUMBERS);
  m.set(n, "n");
  m.delete(0);
  const back = new Map(m);
  return `${[...back.keys()].join(",")} ${NUMBERS.size} ${[...NUMBERS.values()].length}`;
}
