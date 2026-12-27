type Score = 1 | 2 | 3 | 4 | 5;
type Odd = -1 | 7 | 10;
type Count = { counts: Record<Score, number>; note: Partial<Record<Odd, string>> };

const NAMES: Record<Score, string> = { 1: "bad", 2: "poor", 3: "fine", 4: "good", 5: "great" };
const ODDS: Record<Odd, string> = { 10: "ten", [-1]: "less", "7": "seven" };

function scoreOf(n: i64): Score {
  const all: Score[] = [1, 2, 3, 4, 5];
  return all[Math.abs(n % 5)]!;
}

function oddOf(n: i64): Odd {
  return n % 3 === 0 ? -1 : n % 3 === 1 ? 7 : 10;
}

export function named(n: i64): string {
  return `${NAMES[scoreOf(n)]} ${ODDS[oddOf(n)]} ${NAMES[3]} ${ODDS[-1]} ${ODDS[7]}`;
}

export function counted(a: i64, b: i64, c: i64): string {
  const counts: Record<Score, number> = { 1: 0, 2: 0, 3: 0, 4: 0, 5: 0 };
  for (const n of [a, b, c, a, 4]) {
    counts[scoreOf(n)]++;
  }
  counts[2] += 0.5;
  const old = counts[scoreOf(a)]--;
  return `${old} ${counts[1]} ${counts[2]} ${Object.values(counts).join()} ${Object.keys(counts).join("|")}`;
}

export function inOrder(n: i64): string {
  const odd: Record<Odd, i64> = { [-1]: n, 10: 2, 7: 3 };
  odd[oddOf(n)] = 100;
  let out = "";
  for (const [key, v] of Object.entries(odd)) {
    out += `${key}=${v};`;
  }
  return `${out} ${Object.keys(odd).join()} ${JSON.stringify(odd)}`;
}

export function some(n: i64): string {
  const p: Partial<Record<Odd, string>> = { 7: "seven" };
  p[oddOf(n)] = `set ${n}`;
  const had = Object.hasOwn(p, 7);
  delete p[7];
  const { 10: ten = "no ten", [-1]: less } = p;
  p[-1] ??= "filled";
  return `${had} ${ten} ${less ?? "none"} ${p[7] ?? "gone"} ${Object.keys(p).join()} ${JSON.stringify(p)}`;
}

export function copied(n: i64): string {
  const first: Record<Score, i64> = { 1: 1, 2: 2, 3: 3, 4: 4, 5: 5 };
  const second = { ...first, 3: n, [scoreOf(n)]: 50 };
  const { 1: one, 5: five } = second;
  let held = 0;
  ({ 3: held } = second);
  return `${one} ${five} ${held} ${first[3]} ${second[scoreOf(n)]}`;
}

function read<K extends Score, V>(r: Readonly<Record<K, V>>, k: K): V {
  return r[k];
}

function readSome<K extends Score>(r: Partial<Record<K, string>>, k: K): string {
  return r[k] ?? "none";
}

export function generic(n: i64): string {
  const r: Record<1 | 2, string> = { 1: "a", 2: "b" };
  const s: Partial<Record<Score, string>> = { 4: "four" };
  return `${read(r, n % 2 === 0 ? 1 : 2)} ${read(NAMES, scoreOf(n))} ${readSome(s, scoreOf(n))}`;
}

export function grouped(a: i64, b: i64): string {
  const by: Partial<Record<Score, i64[]>> = Object.groupBy([a, b, 3, 9, 14], (n) => scoreOf(n));
  const made: Partial<Record<Score, i64>> = Object.fromEntries([a, b].map((n): [Score, i64] => [scoreOf(n), n]));
  return `${by[scoreOf(a)]?.join() ?? "none"} ${JSON.stringify(by)} ${JSON.stringify(made)} ${made[1] ?? "none"}`;
}

const READ = ['{"1":1,"2":2.5,"3":3,"4":4,"5":5}', '{"5":1,"4":2,"3":3,"2":4,"1":5}', '{"1":1}', '{"1":1,"2":2,"3":3,"4":4,"5":5,"6":6}'];

export function parsed(i: i64): string {
  const got = parseJson<Record<Score, number>>(READ[Math.abs(i % 4)] ?? "");
  if (!got.ok) {
    return "does not fit";
  }
  const value: Record<Score, number> = got.value;
  return `${value[1]} ${value[scoreOf(i)]} ${JSON.stringify(value)}`;
}

export function held(n: i64): string {
  const c: Count = { counts: { 1: 1, 2: 2, 3: 3, 4: 4, 5: 5 }, note: { 10: "x" } };
  c.counts[5] = n;
  c.note[oddOf(n)] = "y";
  const list: Count[] = [c, { ...c, counts: { ...c.counts, 1: 9 } }];
  return JSON.stringify(list);
}

type Short = Pick<Record<Score, string>, 1 | 2>;
type Rest = Omit<Record<Score, string>, 1 | 2 | 3>;

export function parts(n: i64): string {
  const a: Short = { 1: "one", 2: "two" };
  const b: Rest = { 4: "four", 5: `${n}` };
  const c = { 1: "x", 2: "y" } satisfies Record<1 | 2, string>;
  return `${a[1]} ${b[5]} ${c[2]} ${Object.keys(b).join()} ${Object.values(b).join()}`;
}
