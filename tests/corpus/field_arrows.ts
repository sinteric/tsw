class Tally {
  n = 0;
  add = (x: i64) => {
    this.n += x;
    return this;
  };
  show = () => `${this.n}`;
}

class Shelf {
  items: i64[] = [];
  label: string;
  onAdd = (x: i64): void => {
    this.items.push(x);
  };
  constructor(label: string) {
    this.label = label;
    this.onAdd(1);
  }
  text(): string {
    return `${this.label}${this.items.join()}`;
  }
}

export function tallied(): string {
  const a = new Tally();
  return a.add(2).add(3).show();
}

export function shelved(): string {
  const b = new Shelf("q");
  [1, 2].forEach(b.onAdd);
  return b.text();
}
type Handler = (x: i64) => void;

class Counter {
  #n: i64;
  readonly #on: Handler[] = [];
  constructor(start: i64 = 0) {
    this.#n = start;
  }
  get value(): i64 {
    return this.#n;
  }
  up = (by: i64) => {
    this.#n += by;
    this.tell();
  };
  down = (by: i64) => this.up(-by);
  listen = (h: Handler) => {
    this.#on.push(h);
    return () => this.stop(h);
  };
  stop = (h: Handler) => {
    const i = this.#on.indexOf(h);
    if (i >= 0) this.#on.splice(i, 1);
  };
  private tell() {
    for (const h of this.#on) h(this.#n);
  }
  twice = (x: i64) => this.half(x) * 4;
  half = (x: i64) => x + this.#n;
  isBig = () => this.twice(1) > 10;
}

interface Ups {
  up: (by: i64) => void;
}
const run = (u: Ups) => {
  u.up(5);
};

export function counted(): string {
  const c = new Counter(1);
  const seen: i64[] = [];
  const off = c.listen((x) => {
    seen.push(x);
  });
  c.up(2);
  c.down(1);
  [3, 4].forEach(c.up);
  run(c);
  off();
  c.up(100);
  const { twice } = c;
  return `${c.value} ${seen.join()} ${twice(1)} ${c.isBig()} ${c.up === c.up} ${new Counter().up === c.up}`;
}

class Bag<T> {
  items: T[] = [];
  add = (x: T) => {
    this.items.push(x);
    return this;
  };
  first = () => this.items[0] ?? null;
  map = (f: (x: T) => T) => this.items.map(f);
}

export function bagged(): string {
  return (
    new Bag<i64>()
      .add(1)
      .add(2)
      .map((x) => x * 3)
      .join() + `${new Bag<string>().add("k").first() ?? "-"}`
  );
}

class Bad extends Error {
  code = 1;
  show = () => `${this.message} ${this.code}`;
  constructor(m: string) {
    super(m);
    this.code = 2;
  }
}

export function shown(): string {
  return new Bad("bad").show();
}

class Loader {
  n = 1;
  load = async (x: i64): Promise<i64> => {
    return this.n + x;
  };
  twice = async () => (await this.load(1)) + 1;
}

export async function loaded(): Promise<i64> {
  return await new Loader().twice();
}

class Base extends Error {
  n = 3;
  show = () => `${this.message}${this.n}`;
}

class Wider extends Base {
  m = 4;
  extra = () => this.show() + `${this.m}`;
}

export function widened(): string {
  return new Wider("x").extra();
}

export function narrowed(): string {
  const b: Base = new Wider("y");
  return b.show();
}

class Sum extends Error {
  m = 4;
  more = () => this.add(1);
  add = (x: i64) => {
    this.m += x;
    return this.m;
  };
}

class Told extends Sum {
  tell = () => this.more() + this.add(2);
}

export function told(): i64 {
  return new Told("x").tell();
}

class Hi {
  constructor(
    readonly name: string,
    private n: i64 = 1,
  ) {}
  hi = () => `${this.name}${this.n}`;
  bump = () => {
    this.n++;
  };
}

export function greeted(): string {
  const p = new Hi("a");
  p.bump();
  return p.hi();
}

class Store {
  items = new Map<string, i64>();
  put = (k: string, v: i64) => this.items.set(k, v);
  has = (k: string) => this.items.has(k);
  big = (k: string) => (this.items.get(k) ?? 0) > 2;
  at = (k: string) => {
    if (!this.has(k)) throw new Error("none " + k);
    return this.items.get(k)!;
  };
}

export function stored(): string {
  const w = new Store();
  w.put("a", 1);
  w.put("b", 5);
  try {
    w.at("z");
  } catch (e) {
    return `${w.big("a")}${w.big("b")}${w.at("b")}` + (e as Error).message;
  }
  return "";
}

class Rate {
  rate = 1;
  set = (r: number) => {
    this.rate = r;
  };
  of = (x: number) => x * this.rate;
}

export function rated(): number {
  const t = new Rate();
  t.set(1.5);
  return t.of(3);
}
