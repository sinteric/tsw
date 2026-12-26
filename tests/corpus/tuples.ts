type Pair = [string, i64];
type Size = "small" | "large";
type Row = { id: string; n: i64 };
type Entry<K, V> = [key: K, value: V];

const DAYS: readonly [string, i64][] = [["mon", 1], ["tue", 2], ["wed", 3]];
const CODES = [["ok", 200], ["missing", 404]] as const;

function pairOf(name: string, n: i64): Pair {
  return [name, n];
}

function swap<A, B>(p: readonly [A, B]): [B, A] {
  return [p[1], p[0]];
}

function find<V>(all: readonly (readonly [string, V])[], key: string): V | null {
  for (const [k, v] of all) {
    if (k === key) return v;
  }
  return null;
}

function entries<V>(names: readonly string[], values: readonly V[]): Entry<string, V>[] {
  const out: Entry<string, V>[] = [];
  names.forEach((name, i) => {
    const v = values[i];
    if (v !== null) out.push([name, v]);
  });
  return out;
}

export function read(n: i64): string {
  const p: Pair = ["k", n];
  const [name, count] = p;
  return `${p[0]} ${p[1]} ${name} ${count} ${p.length}`;
}

export function change(n: i64): i64 {
  const p: [i64, i64] = [n, 1];
  p[0] = 5;
  p[0] += 2;
  p[1]++;
  [p[0], p[1]] = [p[1], p[0]];
  return p[0] * 10 + p[1];
}

export function given(n: i64): string {
  const [name, count] = pairOf("made", n);
  const back = swap(pairOf(name, count));
  return `${back[0]}:${back[1]}`;
}

export function listed(n: i64): string {
  const all: Pair[] = [["b", n], ["a", 2], ["c", 1]];
  all.push(["d", 0]);
  all.sort((x, y) => x[1] - y[1]);
  return all.map(([name, count]) => `${name}=${count}`).join(" ");
}

export function looped(n: i64): i64 {
  let sum = 0;
  for (const [day, i] of DAYS) sum += i * day.length + n;
  for (const [text, code] of CODES) sum += code + text.length;
  return sum;
}

export function inferred(n: i64): string {
  const rows: Row[] = [{ id: "x", n }, { id: "y", n: 7 }];
  const one = find(rows.map((r) => [r.id, r]), "y");
  const two = find([["a", 1], ["b", 2.5]], "b");
  const three = find([["a", null], ["b", n]], "a");
  const four = find(rows.map((r) => {
    if (r.n > 5) return ["big", r.n];
    return [r.id, r.n];
  }), "big");
  return `${one?.n ?? -1} ${two ?? 0} ${three ?? -2} ${four ?? -3}`;
}

export function nested(n: i64): string {
  const p: [i64, [string, Size]] = [n, ["in", "large"]];
  const [a, [b, c]] = p;
  p[1][1] = "small";
  return `${a} ${b} ${c} ${p[1][1]} ${p[1].length}`;
}

export function missing(n: i64): string {
  let p: [string | null, i64] | null = null;
  if (n > 0) p = [null, n];
  if (n > 1) p = ["two", n];
  const name = p?.[0] ?? "none";
  if (p !== null && p[0] !== null) return `${name} ${p[0].length}`;
  return `${name} ${p?.[1] ?? -1}`;
}

export function held(n: i64): string {
  const range: { at: [number, number]; name: string } = { at: [0, 1], name: "r" };
  range.at[1] = 7;
  const copy = { ...range, at: [range.at[1], n] };
  const [low, high] = range.at;
  return `${high - low} ${copy.at.length}`;
}

export function zipped(n: i64): string {
  const all = entries(["a", "b", "c"], [n, n + 1]);
  const marks = [3, 1].map((x, i) => [x, i] as const);
  let out = "";
  for (const [k, v] of all) out += `${k}${v};`;
  for (const [x, i] of marks) out += `${x}@${i};`;
  return out;
}
