interface Rule {
  name: string;
  test: (s: string) => boolean;
}
function rule(name: string, words: string[]): Rule {
  const all = new Set(words);
  return { name, test: (s) => all.has(s) };
}
function primes(n: i64): i64[] {
  const out: i64[] = [];
  for (let i = 2; i < n; i++) if (out.every((p) => i % p !== 0)) out.push(i);
  return out;
}
class Point {
  constructor(
    readonly x: number,
    readonly y: number,
  ) {}
  plus(o: Point): Point {
    return new Point(this.x + o.x, this.y + o.y);
  }
}
const PRIMES = primes(50);
const COUNT = PRIMES.length;
const NAME = `${"ab".toUpperCase()}${COUNT}`;
const FRUIT = rule("fruit", ["apple", "pear"]);
const ORIGIN = new Point(0.5, 1);
const FAR = ORIGIN.plus(new Point(2, 3));
const HALF = Math.sqrt(2) / 2;
const twice = (x: i64) => x * 2;
const EVEN = [1, 2, 3].map(twice);
const BY = new Map(PRIMES.map((p) => [p, `p${p}`] as const));
export function run(k: i64): string {
  return `${NAME} ${COUNT} ${FAR.x} ${HALF} ${EVEN.join()} ${FRUIT.test("pear")} ${BY.get(k) ?? "-"} ${PRIMES[k] ?? 0}`;
}
type Tree = { name: string; kids: Tree[] };
type Shape = { kind: "sq"; side: number } | { kind: "dot" };
interface Node {
  id: i64;
  next: Node | null;
}
class Money {
  #n: i64;
  constructor(n: i64) {
    this.#n = n;
  }
  get n(): i64 {
    return this.#n;
  }
  add(m: Money): Money {
    return new Money(this.#n + m.#n);
  }
}
const tree = (n: string, kids: Tree[]): Tree => ({ name: n, kids });
function ring(): Node {
  const a: Node = { id: 1, next: null };
  const b: Node = { id: 2, next: a };
  a.next = b;
  return a;
}
function shapes(): Shape[] {
  return [{ kind: "sq", side: 1.5 }, { kind: "dot" }];
}
function maybe(k: i64): string | null {
  return k > 1 ? "yes" : null;
}
function opt(k: i64): i64 | null {
  return k > 1 ? 7 : null;
}
function mixed(): (string | number | null)[] {
  return ["a", 1.5, null, 3];
}
function adder(n: i64): (x: i64) => i64 {
  return (x) => x + n;
}
function counterFree(): () => string {
  const xs = ["p", "q"];
  return () => xs.join("-");
}
const T = tree("root", [tree("a", []), tree("b", [tree("c", [])])]);
const R = ring();
const S = shapes();
const M1 = maybe(1);
const M2 = maybe(2);
const O1 = opt(1);
const O2 = opt(2);
const X = mixed();
const ADD5 = adder(5);
const TXT = counterFree();
const BIG = new Money(5).add(new Money(6));
const SET = new Set(["x", "y"].map((s) => s + s));
const REC: Record<string, i64> = Object.fromEntries(
  ["a", "b"].map((k, i) => [k + k, i + 10] as const),
);
const F = [1, 2, 3].map((x) => x / 2);
const DAY = Temporal.PlainDate.from("2026-12-28").add({ days: 5 });
const RX = new Set([/a+/g.flags]);
const D = [decimal("1"), decimal("2.5")].reduce((a, b) => a.add(b));
const SHARED = [T, T];
const NAN = Math.sqrt(-1);
const BYTES = toUtf8("héllo");
function show(t: Tree): string {
  return `${t.name}(${t.kids.map(show).join()})`;
}
export function values(k: i64): string {
  const parts: string[] = [];
  parts.push(show(T), `${R.next!.next === R}`, `${R.next!.id}`);
  parts.push(S.map((s) => (s.kind === "sq" ? `${s.side}` : s.kind)).join());
  parts.push(`${M1 ?? "none"} ${M2 ?? "none"} ${O1 ?? 0} ${O2 ?? 0}`);
  parts.push(X.map((x) => (typeof x === "string" ? x : x === null ? "null" : `${x + 1}`)).join());
  parts.push(`${ADD5(k)} ${TXT()} ${BIG.n}`);
  parts.push([...SET].join(), `${SET.has("xx")} ${REC["bb"] ?? 0}`, F.join());
  parts.push(
    DAY.toString(),
    `${D}`,
    `${SHARED[0] === SHARED[1]} ${SHARED[0] === T} ${NAN} ${BYTES.join()}`,
  );
  return parts.join("|");
}
