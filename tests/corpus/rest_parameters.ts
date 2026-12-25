type Shape = { kind: "dot"; n: i64 } | { kind: "line" };

function sum(first: i64, ...more: i64[]): i64 {
  let s = first;
  for (const x of more) {
    s += x;
  }
  return s;
}

function average(...xs: number[]): number {
  let s = 0;
  for (const x of xs) {
    s += x;
  }
  return s / xs.length;
}

function list<T>(...xs: readonly T[]): T[] {
  return [...xs];
}

function count<T>(label: string, ...groups: T[][]): i64 {
  return groups.reduce((n, g) => n + g.length, label.length);
}

function label(n: i64, step: i64 = 5, ...tags: string[]): string {
  return `${n} ${step} ${tags.join("|")}`;
}

function pair(...[a, b = "none"]: string[]): string {
  return `${a ?? "-"}${b}`;
}

function dots(...shapes: Shape[]): i64 {
  let n = 0;
  for (const s of shapes) {
    if (s.kind === "dot") {
      n += s.n;
    }
  }
  return n;
}

function runAll(n: i64, ...steps: ((x: i64) => i64)[]): i64 {
  return steps.reduce((x, step) => step(x), n);
}

async function later(...xs: i64[]): Promise<i64> {
  return xs.length;
}

class Bag {
  items: string[];
  constructor(...items: string[]) {
    this.items = items;
  }
  add(...more: string[]): i64 {
    for (const m of more) {
      this.items.push(m);
    }
    return this.items.length;
  }
}

class Missing extends Error {
  parts: string[];
  constructor(message: string, ...parts: string[]) {
    super(message);
    this.name = "Missing";
    this.parts = parts;
  }
}

class MissingFields extends Missing {
  constructor(...parts: string[]) {
    super("fields", ...parts);
    this.name = "MissingFields";
  }
}

export function sums(n: i64): i64 {
  const xs = [n, 2, 3];
  return sum(1) + sum(1, 2, 3) + sum(n, ...xs) + sum(n, 4, ...xs, 5);
}

export function averages(n: i64): f64 {
  const xs = [n, 1];
  return average(n, 2.5) + average(1, ...xs, n) + average(...[0.5, 1.5]);
}

export function lists(n: i64): i64 {
  return list(n, 2, ...[n, n]).length * 10 + list<string>().length;
}

export function groups(n: i64): i64 {
  return (
    count("a", [n], [n, n]) * 100 +
    count<string>("b", ...[["x"], ["y", "z"]]) * 10 +
    count<i64>("c")
  );
}

export function labels(n: i64): string {
  return `${label(n)}/${label(n, 2)}/${label(n, 2, "x", ...["y", "z"])}`;
}

export function pairs(): string {
  return `${pair()} ${pair("a")} ${pair("a", "b", "c")}`;
}

export function shapes(n: i64): i64 {
  return dots({ kind: "dot", n }, { kind: "line" }, { kind: "dot", n: 2 });
}

export function steps(n: i64): i64 {
  return runAll(
    n % 1000,
    (x) => x + n % 7,
    (x) => x * 2,
  );
}

export async function waits(n: i64): Promise<i64> {
  const some = await later(n, ...[1, 2]);
  const none = await later();
  return some * 10 + none;
}

export function inside(n: i64): i64 {
  const xs = [n];
  const grow = (k: i64, ...own: i64[]): i64 => {
    own.push(k);
    return own.length;
  };
  return grow(1, ...xs) * 100 + grow(2) * 10 + xs.length;
}

export function bags(): string {
  const b = new Bag("a", ...["b", "c"]);
  const n = b.add("d", "e") + b.add();
  return `${n} ${b.items.join(",")} ${new Bag().items.length}`;
}

export function fields(n: i64): i64 {
  try {
    if (n > 0) {
      throw new MissingFields("a", "b");
    }
    throw new Missing("one", ...["a", "b", "c"]);
  } catch (e) {
    return e instanceof Missing ? e.parts.length : -1;
  }
}

export function held(n: i64): i64 {
  const f = (...xs: i64[]): i64 => xs.length;
  const g = (k: i64): i64 => {
    if (k <= 0) {
      return 0;
    }
    return f(k, k) + g(k - 1);
  };
  function down(k: i64, ...seen: i64[]): i64 {
    return k <= 0 ? seen.length : down(k - 1, k, ...seen);
  }
  return f(n) * 100 + g(3) * 10 + down(4);
}
