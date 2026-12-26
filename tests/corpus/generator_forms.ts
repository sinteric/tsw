type Row = { id: i64; name: string };
function* rows(n: i64): Generator<Row | null> {
  for (let i = 0; i < n; i++) {
    yield i % 2 === 0 ? { id: i, name: `r${i}` } : null;
  }
}
export function names(n: i64): string {
  let out = "";
  for (const r of rows(n % 9)) {
    if (r) {
      out += r.name;
    } else {
      out += "-";
    }
  }
  return out;
}
function* maybe(n: i64): Generator<i64 | null> {
  yield null;
  yield n;
  yield 0;
  yield null;
}
export function maybes(n: i64): string {
  return [...maybe(n)].map((x) => `${x ?? "none"}`).join(" ");
}
function* pairs<T>(
  xs: readonly T[],
  { from = 0, by }: { from?: i64; by: i64 },
): Generator<[T, i64]> {
  for (let i = from; i < xs.length; i += by) {
    const x = xs[i];
    if (x !== null) {
      yield [x, i];
    }
  }
}
export function generic(n: i64): string {
  const out: string[] = [];
  for (const [a, i] of pairs(["a", "b", "c", "d"], { by: 2 })) {
    out.push(`${a}${i}`);
  }
  for (const [a, i] of pairs([1.5, 2.5, n % 3], { from: 1, by: 1 })) {
    out.push(`${a}${i}`);
  }
  return out.join(" ");
}
function* caught(n: i64): Generator<string> {
  let ended = 0;
  try {
    yield "one";
    if (n > 0) {
      throw new Error("bad");
    }
    yield "two";
  } catch (e) {
    yield e instanceof Error ? e.message : "?";
    yield "after";
  } finally {
    ended += n;
  }
  yield `end ${ended}`;
}
export function catches(n: i64): string {
  return [...caught(n)].join(" ");
}
function* fails(n: i64): Generator<i64> {
  yield 1;
  throw new Error(`failed ${n}`);
}
export function failing(n: i64): string {
  let s = "";
  const g = fails(n);
  try {
    for (const x of g) {
      s += `${x}`;
    }
  } catch (e) {
    s += e instanceof Error ? e.message : "";
  }
  const after = g.next();
  return s + (after.done ? " done" : " more");
}
function* outer(said: string[]): Generator<i64> {
  try {
    yield* inner(said);
  } finally {
    said.push("outer");
  }
}
function* inner(said: string[]): Generator<i64> {
  try {
    yield 1;
    yield 2;
    yield 3;
  } finally {
    said.push("inner");
  }
}
export function closing(n: i64): string {
  const said: string[] = [];
  for (const x of outer(said)) {
    said.push(`${x}`);
    if (x >= n) {
      break;
    }
  }
  return said.join(" ");
}
function early(said: string[], n: i64): i64 {
  for (const x of outer(said)) {
    if (x > n % 4) {
      return x * 10;
    }
  }
  return -1;
}
export function returns(n: i64): string {
  const said: string[] = [];
  const x = early(said, n);
  return `${x} ${said.join(" ")}`;
}
export function labels(n: i64): string {
  const said: string[] = [];
  all: for (const a of outer(said)) {
    for (const b of inner(said)) {
      if (b === 2 && a === 1) {
        continue all;
      }
      if (a === 3) {
        break all;
      }
      said.push(`${a}${b}`);
    }
  }
  return `${said.join(" ")}${n}`;
}
export function counter(n: i64): string {
  let made = 0;
  function* next(): Generator<i64> {
    while (true) {
      made += 1;
      yield made;
    }
  }
  const a = next();
  const b = next();
  a.next();
  b.next();
  a.next();
  made += n % 5;
  const c = a.next();
  return `${made} ${c.done ? 0 : c.value}`;
}
class Bag<T> {
  #items: T[] = [];
  add(x: T): void {
    this.#items.push(x);
  }
  *#all(): Generator<T> {
    for (const x of this.#items) {
      yield x;
    }
  }
  *twice(): Generator<T> {
    yield* this.#all();
    yield* this.#all();
  }
  static *of(n: i64): Generator<Bag<i64>> {
    for (let i = 0; i < n; i++) {
      const b = new Bag<i64>();
      b.add(i);
      yield b;
    }
  }
}
export function bags(n: i64): string {
  const b = new Bag<f64>();
  b.add(1.5);
  b.add(n);
  return [...b.twice()].join(" ");
}
type Kind = "a" | "b";
function* kinds(): Generator<Kind> {
  yield "a";
  yield "b";
}
function join(g: Generator<string>): string {
  return [...g].join("+");
}
function* strs(): Generator<string> {
  yield "x";
}
export function covariant(n: i64): string {
  return n > 0 ? join(strs()) : [...kinds()].join("*");
}
function* perms(xs: i64[], k: i64): Generator<i64[]> {
  if (k === xs.length) {
    yield [...xs];
    return;
  }
  for (let i = k; i < xs.length; i++) {
    const a = xs[k]!;
    xs[k] = xs[i]!;
    xs[i] = a;
    yield* perms(xs, k + 1);
    const b = xs[k]!;
    xs[k] = xs[i]!;
    xs[i] = b;
  }
}
export function permutations(n: i64): string {
  return [...perms([1, 2, 3, n], 0)].map((p) => p.join("")).join(" ");
}
