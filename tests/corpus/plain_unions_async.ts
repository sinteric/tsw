declare function getNum(id: i64): i64;
declare function loadNum(id: i64): Promise<i64>;
type Value = string | i64 | boolean | i64[] | { a: string; b: Size } | (() => string) | null;
type Size = string | i64;
function show(v: Value): string {
  if (v === null) return "null";
  if (typeof v === "function") return v();
  if (Array.isArray(v)) return `[${v.join()}]`;
  if (typeof v === "object") return `{${v.a}${v.b}}`;
  return `${v}`;
}

function wrap<T>(x: T | T[]): T[] {
  return Array.isArray(x) ? x : [x];
}

export function wrapped(n: i64): string {
  return wrap<i64>(n).length.toString() + wrap<i64>([1, 2]).join() + wrap<string>("a").join();
}

export async function waits(n: i64): Promise<string> {
  const all: Value[] = [
    "s",
    n,
    true,
    [n, 2],
    { a: "x", b: n },
    { a: "y", b: "z" },
    () => `f${n}`,
    null,
  ];
  const got = await loadNum(n);
  let v: Value = got > 2 ? "big" : { a: "small", b: got };
  let out = all.map(show).join(" ");
  const more = await loadNum(n + 1);
  out += show(v) + more.toString();
  v = [more];
  const w: Value = v;
  await loadNum(n + 2);
  return out + show(w);
}

const NAMES: readonly (string | i64)[] = ["one", 2, "three"];
const PICKED: string | i64 = 4;
const SAME = PICKED === 4;
const TEXT = `${PICKED}!`;
export function fromConstants(n: i64): string {
  return `${NAMES[n % 3] ?? "-"}${TEXT}${SAME}`;
}

const DEFAULT: { size: Size; list: readonly Size[] } = { size: "auto", list: [1, "b"] };
export function spread(n: i64): string {
  const o = { ...DEFAULT, size: n };
  const p: { size: Size; list: readonly Size[] } = { ...DEFAULT, size: n };
  const swap = (x: Size): Size => (typeof x === "string" ? x.length : `${x}`);
  return `${o.size}${p.size}${DEFAULT.size}${swap(p.size)}${DEFAULT.list.map(swap).join()}`;
}

export function captured(n: i64): string {
  let x: Size = n;
  const f = (): void => {
    x = typeof x === "string" ? 7 : "seven";
  };
  f();
  const a = `${x}`;
  f();
  return a + `${x}`;
}
