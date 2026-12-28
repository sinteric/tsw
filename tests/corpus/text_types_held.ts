type YM = `${number}-${number}`;
type Key = `${"a" | "b"}:${string}`;
type Nested = `<${Key}>`;
type Px = `${number}px` | "auto";
type Mixed = YM | i64 | null;
interface Box {
  w: Px;
  h?: Px;
  at: YM[];
  by: Map<Key, i64>;
}
class Cal {
  start: YM = "2020-1";
  #last: YM | null = null;
  constructor(readonly first: YM) {}
  set(y: i64): YM {
    this.#last = `${y}-1`;
    return this.#last;
  }
  get last(): YM {
    return this.#last ?? this.start;
  }
}
function make(n: i64): Box {
  const by = new Map<Key, i64>([
    ["a:x", 1],
    [`b:${n}`, n],
  ]);
  return { w: `${n}px`, at: [`${n}-0.5`], by };
}
export function boxes(n: i64): string {
  const b = make(n);
  b.h = n > 0 ? "auto" : `${n}px`;
  b.at.push("1-1");
  const { w, h = "auto", at } = b;
  let keys = "";
  for (const k of b.by.keys()) keys += k;
  return w + h + at.join() + keys;
}
export function cal(n: i64): string {
  const c = new Cal(`${n}-9`);
  const before = c.last;
  c.set(n);
  return c.first + before + c.last;
}
function mixed(m: Mixed): string {
  if (m === null) return "null";
  if (typeof m === "string") {
    const y: YM = m;
    return y.toUpperCase();
  }
  return String(m + 1);
}
export function mix(n: i64): string {
  return mixed(`${n}-1`) + mixed(n) + mixed(null) + mixed("3-4");
}
function nest(k: Key): Nested {
  return `<${k}>`;
}
export function nests(n: i64): string {
  return nest("a:") + nest(`b:${n}é`);
}
function pick(f: (k: Key) => YM, k: Key): YM {
  return f(k);
}
export function fns(n: i64): string {
  return pick((k) => `${k.length}-${n}`, "a:zz");
}
export function eqs(n: i64): string {
  const a: YM = `${n}-1`;
  const b: YM = "1-1";
  const s: string = "1-1";
  return `${a === b} ${a === "1-1"} ${a !== s} ${a < b}`;
}
export function sw(n: i64): string {
  const a: YM = `${n}-1`;
  switch (a) {
    case "1-1":
      return "one";
    case "2-1":
      return "two";
    default:
      return "other " + a;
  }
}
export function sw2(n: i64): string {
  const p: Px = n > 1 ? "auto" : `${n}px`;
  switch (p) {
    case "auto":
      return "A";
    default: {
      const q: `${number}px` = p;
      return q;
    }
  }
}
function isYM(s: string): s is YM {
  return s.length === 3 && s[1] === "-";
}
export function guard(n: i64): string {
  const all = ["1-2", "x", `${n}-2`];
  const ok: YM[] = all.filter(isYM);
  return ok.join(";");
}
export function cast(n: i64): string {
  const parts = ["2024", String(n).padStart(2, "0")];
  const ym = parts.join("-") as YM;
  const back = ym as string;
  const list = [`${n}-1`, "2-2"] satisfies YM[];
  return ym + back + list.join();
}
async function later(n: i64): Promise<YM> {
  const x = await loadNum(n);
  return `${n}-${x}`;
}
declare function loadNum(n: i64): Promise<i64>;
export async function waits(n: i64): Promise<string> {
  const a = await later(n);
  const b: YM = a;
  return b;
}
export function nullish(n: i64): string {
  const m: YM | null = n > 0 ? `${n}-1` : null;
  const o: YM = m ?? "0-0";
  const t = m?.length ?? 9;
  return `${o}${t}`;
}
export function tern(n: i64): string {
  const o: YM = n > 0 ? `${n}-1` : n < 0 ? "0-0" : `${1.5}-${n}`;
  return o;
}
