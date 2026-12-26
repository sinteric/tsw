type Row = { id: i64; name: string; tags: string[] };

declare function loadNum(k: i64): Promise<i64>;

class Box<T> {
  private value: T;
  constructor(value: T) {
    this.value = value;
  }
  get(): T {
    return this.value;
  }
  map<U>(f: (x: T) => U): Box<U> {
    return new Box<U>(f(this.value));
  }
  pair<U>(other: U): [T, U] {
    return [this.value, other];
  }
  or<T>(other: T): T {
    return other;
  }
  field<K extends keyof T>(k: K): T[K] {
    return this.value[k];
  }
  set<K extends keyof T>(k: K, x: T[K]): Holds<T> {
    this.value[k] = x;
    return { value: this.value };
  }
}

type Holds<T> = { value: T };

class List<T> {
  private xs: T[];
  constructor(xs: T[]) {
    this.xs = xs;
  }
  fold<A>(start: A, f: (a: A, x: T) => A): A {
    let a = start;
    for (const x of this.xs) {
      a = f(a, x);
    }
    return a;
  }
  groups<K extends string>(f: (x: T) => K): Map<K, T[]> {
    const m = new Map<K, T[]>();
    for (const x of this.xs) {
      const k = f(x);
      const xs = m.get(k);
      if (xs) {
        xs.push(x);
      } else {
        m.set(k, [x]);
      }
    }
    return m;
  }
  zip<U>(other: List<U>): List<[T, U]> {
    const out: [T, U][] = [];
    for (const [i, x] of this.xs.entries()) {
      const y = other.xs[i];
      if (y !== null) {
        out.push([x, y]);
      }
    }
    return new List(out);
  }
  repeat<U>(x: U, n: i64): U[] {
    return n <= 0 ? [] : [x, ...this.repeat(x, n - 1)];
  }
}

class Store {
  private rows: Row[] = [];
  private seen: i64 = 0;
  add(...rows: Row[]): void {
    this.rows.push(...rows);
  }
  column<K extends keyof Row>(k: K): Row[K][] {
    this.seen += 1;
    return this.rows.map((r) => r[k]);
  }
  where<K extends "id" | "name">(k: K, x: Row[K]): i64 {
    return this.rows.filter((r) => r[k] === x).length;
  }
  count<T = string>(x: T | null = null, ...rest: T[]): i64 {
    return this.#twice(rest).length + (x === null ? 0 : 1);
  }
  #twice<T>(xs: T[]): T[] {
    return [...xs, ...xs];
  }
  async load<T>(x: T, wait: i64): Promise<T> {
    let left = wait;
    while (left > 0) {
      const n = await loadNum(1);
      this.seen += n;
      left -= 1;
    }
    return x;
  }
  get size(): i64 {
    return this.seen;
  }
}

class Refused extends Error {
  told<T>(x: T, show: (x: T) => string): string {
    return `${this.message}: ${show(x)}`;
  }
}

export function boxes(n: i64): string {
  const b = new Box(n);
  const [a, c] = b.pair("x");
  const r = b.map((x) => ({ id: x, name: `n${x}`, tags: ["t"] }));
  r.set("name", "changed");
  const twice = r.map((x) => x.id * 2).map((x) => x / 4);
  return `${a}${c} ${b.or("y")} ${r.field("name")} ${r.field("tags").length} ${twice.get()} ${b.map<string>((x) => `<${x}>`).get()}`;
}

export function lists(n: i64): string {
  const l = new List([1, 2, n]);
  const text = l.fold("", (a, x) => `${a},${x}`);
  const sum = l.fold(0, (a, x) => a + x);
  const g = l.groups((x) => (x > 1 ? "big" : "small"));
  const z = l.zip(new List(["a", "b"])).fold("", (a, [x, y]) => a + `${x}${y}`);
  return `${text} ${sum} ${g.size} ${g.get("big")?.length ?? 0} ${z} ${l.repeat("ab", 3).join("")} ${l.repeat(n, 2).length}`;
}

export function stores(id: i64): string {
  const s = new Store();
  s.add({ id, name: "a", tags: [] }, { id: 2, name: "b", tags: ["x", "y"] });
  const tags = s.column("tags").map((t) => t.length);
  return `${s.column("name").join()} ${s.column("id").join()} ${tags.join()} ${s.where("id", 2)} ${s.where("name", "a")} ${s.count()} ${s.count(1, 2, 3)} ${s.count("a")} ${s.size}`;
}

export async function loads(n: i64): Promise<string> {
  const s = new Store();
  const a = await s.load("text", 2);
  const b = await s.load({ id: n }, 1);
  const c = await s.load<i64 | null>(null, 0);
  return `${a} ${b.id} ${c ?? -1} ${s.size}`;
}

export function refused(n: i64): string {
  try {
    if (n > 0) {
      throw new Refused("no");
    }
    return "fine";
  } catch (e) {
    return e instanceof Refused ? e.told(n, (x) => `${x + 1}`) : "other";
  }
}
