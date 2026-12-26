declare function loadNum(id: i64): Promise<i64>;

interface Store<T> {
  readonly size: i64;
  get(key: string): T | null;
  put(key: string, value: T): void;
  each(f: (value: T, at: i64) => void): void;
}
class Memory<T> implements Store<T> {
  size: i64 = 0;
  #all: Map<string, T> = new Map();
  get(key: string): T | null {
    return this.#all.get(key) ?? null;
  }
  put(key: string, value: T): i64 {
    this.#all.set(key, value);
    this.size = this.#all.size;
    return this.size;
  }
  each(f: (value: T, at: i64) => void): void {
    let at = 0;
    for (const v of this.#all.values()) {
      f(v, at);
      at += 1;
    }
  }
}
class Quiet implements Store<i64> {
  size: i64 = 7;
  get(key: string): i64 {
    if (key === "bad") throw new RangeFault("no " + key);
    return key.length;
  }
  put(): void {
    this.size += 1;
  }
  each(f: (value: i64, at: i64) => void): void {
    f(this.size, 2);
  }
}
class RangeFault extends Error {}

function fill(s: Store<i64>, n: i64): string {
  s.put("a", n);
  s.put("bcd", n * 2);
  let sum = 0;
  s.each((v, at) => {
    sum += v * (at + 1);
  });
  return `${s.size}:${s.get("a") ?? -1}:${s.get("zz") ?? -1}:${sum}`;
}
function plain(): Store<i64> {
  const own: Store<i64> = {
    size: 3,
    get(key: string) {
      return key.length;
    },
    put(key, value) {
      
    },
    each(f) {
      f(9, 5);
    },
  };
  return own;
}
export function run(n: i64): string {
  const all: Store<i64>[] = [new Memory<i64>(), new Quiet(), plain()];
  return all.map((s) => fill(s, n)).join(" ");
}
export function caught(n: i64): string {
  const s: Store<i64> = n % 2 === 0 ? new Quiet() : new Memory<i64>();
  try {
    return `${s.get("bad") ?? -5}`;
  } catch (e) {
    return e instanceof RangeFault ? `fault ${e.message}` : "other";
  }
}
interface Source {
  next(): Promise<i64>;
  name(): string;
}
class Counter implements Source {
  at: i64;
  constructor(at: i64) {
    this.at = at;
  }
  async next(): Promise<i64> {
    const got = await loadNum(this.at);
    this.at += got;
    return this.at;
  }
  name() {
    return `counter ${this.at}`;
  }
}
export async function waits(n: i64): Promise<string> {
  const all: Source[] = [
    new Counter(n),
    {
      async next() {
        const got = await loadNum(n + 1);
        return got * 2;
      },
      name: () => "own",
    },
  ];
  let out = "";
  for (const s of all) {
    const a = await s.next();
    const b = await s.next();
    out += `${s.name()} ${a} ${b};`;
  }
  return out;
}
export function which(n: i64): string {
  const all: Source[] = [new Counter(n), { next: async () => 1, name: () => "own" }];
  let out = "";
  for (const s of all) {
    if (s instanceof Counter) {
      s.at += 10;
      out += `counter at ${s.at} `;
    } else {
      out += s.name();
    }
  }
  const maybe: Source | null = n > 1 ? all[0] ?? null : null;
  return `${out} ${maybe?.name() ?? "none"} ${maybe instanceof Counter}`;
}
type Node1 = { kind: "leaf"; value(): i64 } | { kind: "sum"; parts: Node1[]; value(): i64 };
function leaf(v: i64): Node1 {
  return { kind: "leaf", value: () => v };
}
export function tree(n: i64): i64 {
  const parts = [leaf(n), leaf(2)];
  const t: Node1 = {
    kind: "sum",
    parts,
    value() {
      let s = 0;
      for (const p of parts) {
        s += p.kind === "leaf" ? 1 : 2;
      }
      return s;
    },
  };
  return t.kind === "sum" ? t.value() + t.parts.length : 0;
}
interface Shape {
  readonly title: string;
  area(): f64;
  scaled(by: f64): Shape;
}
class Square implements Shape {
  readonly title: string;
  side: f64;
  constructor(side: f64) {
    this.title = "square";
    this.side = side;
  }
  area() {
    return this.side * this.side;
  }
  scaled(by: f64): Square {
    return new Square(this.side * by);
  }
}
class Circle {
  title: string = "circle";
  #r: f64;
  constructor(r: f64) {
    this.#r = r;
  }
  area(): f64 {
    return 3 * this.#r * this.#r;
  }
  scaled(by: f64): Shape {
    return new Circle(this.#r * by);
  }
}
function total(shapes: Shape[]): f64 {
  return shapes.reduce((sum, s) => sum + s.area(), 0);
}
export function shapes(by: f64): string {
  const flat: Shape = { title: "flat", area: () => 1, scaled: (by: f64) => new Square(by) };
  const all: Shape[] = [new Square(2), new Circle(1.5), flat];
  const big = all.map((s) => s.scaled(by));
  const squares = big.filter((s) => s instanceof Square && s.side > 1);
  return `${total(all)} ${total(big)} ${big.map((s) => s.title).join(",")} ${squares.length}`;
}
interface Queue<T> {
  push(x: T): void;
  first(): T | null;
}
interface Counted {
  count(): i64;
}
class List<T> implements Queue<T>, Counted {
  #items: T[] = [];
  push(x: T) {
    this.#items.push(x);
  }
  first(): T | null {
    return this.#items[0] ?? null;
  }
  count() {
    return this.#items.length;
  }
}
function use<T>(q: Queue<T>, xs: T[]): T | null {
  for (const x of xs) q.push(x);
  return q.first();
}
export function queues(n: i64): string {
  const texts = new List<string>();
  const numbers = new List<f64>();
  const a = use(texts, [`${n}`, "b"]);
  const b = use(numbers, [n / 4, 2]);
  return `${a ?? "none"} ${b ?? -1} ${texts.count()} ${numbers.count()}`;
}
