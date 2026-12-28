interface Row {
  id: i64;
  name: string;
  tags: string[];
}
function namer(rows: Row[]) {
  const by = new Map(rows.map((r) => [r.id, r] as const));
  const all = new Set(rows.map((r) => r.name));
  const longest = () =>
    rows
      .reduce((a, r) => {
        a.push(r.name);
        return a;
      }, [] as string[])
      .toSorted()
      .join();
  const groups = (): string => {
    const out = new Map<string, i64>();
    for (const r of rows) {
      for (const t of r.tags) out.set(t, (out.get(t) ?? 0) + 1);
    }
    return [...out].map(([k, v]) => `${k}${v}`).join();
  };
  const walk = () => {
    let s = "";
    for (const [id, r] of by) s += `${id}${r.name}`;
    by.forEach((r, id) => {
      s += r.tags.join("") + `${id}`;
    });
    return s;
  };
  return {
    name: (id: i64) => by.get(id)?.name ?? "-",
    has: (n: string) => all.has(n),
    longest,
    groups,
    walk,
    count: rows.length,
    sorted: () =>
      [...rows]
        .sort((a, b) => b.id - a.id)
        .map((r) => r.id)
        .join(),
  };
}
const N = namer([
  { id: 1, name: "a", tags: ["x", "y"] },
  { id: 2, name: "b", tags: ["x"] },
]);
export function run(k: i64): string {
  return `${N.name(k)} ${N.has("b")} ${N.longest()} ${N.groups()} ${N.walk()} ${N.count} ${N.sorted()}`;
}
const f1 =
  (n: i64) =>
  (x: i64): i64 =>
    x + n;
const ADD = f1(3);
function cmp(desc: boolean): (a: string, b: string) => i64 {
  return (a, b) => (desc ? -1 : 1) * (a < b ? -1 : a > b ? 1 : 0);
}
const DOWN = cmp(true);
function use(f: (x: i64) => i64): i64 {
  return f(1);
}
const TABLE = { add: f1(4), down: cmp(false) };
export function called(k: i64): string {
  return `${ADD(k)} ${[1, 2].map(ADD).join()} ${["a", "c", "b"].sort(DOWN).join()} ${use(ADD)} ${TABLE.add(1)} ${["b", "a"].sort(TABLE.down).join()}`;
}
class Named {
  constructor(readonly name: string) {}
  readonly test = (s: string): boolean => s === this.name;
  plain(s: string): boolean {
    return s === this.name;
  }
}
const R = new Named("x");
function even(): (n: i64) => boolean {
  const isEven = (n: i64): boolean => n === 0 || isOdd(n - 1);
  const isOdd = (n: i64): boolean => n > 0 && isEven(n - 1);
  return isEven;
}
const EVEN = even();
export function rules(k: i64): string {
  return `${R.test("x")} ${R.plain("y")} ${EVEN(k)}`;
}
interface Handler {
  name: string;
  wrapped: () => number;
}
const wrap = (h: Handler): Handler => ({ name: h.name + "!", wrapped: h.wrapped });
const ONE: Handler = wrap({ name: "a", wrapped: () => TWO.name.length });
const TWO: Handler = wrap({ name: ONE.name, wrapped: () => 2 });
function total() {
  return SUM + 1;
}
const SUM = [1, 2, 3].reduce((a, b) => a + b, 0);
const NEXT = total();
function pick<T>(xs: readonly T[], i: number): T {
  return xs[i]!;
}
const P = pick(["a", "b"], 1);
const LIT = { p: P, n: 1 };
const NEG = -SUM;
const TXT = `x${P}`;
export function wrapped(): number {
  return ONE.wrapped() + TWO.wrapped() + NEXT + LIT.n + NEG + TXT.length;
}
