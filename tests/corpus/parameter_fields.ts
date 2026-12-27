declare function askLater(k: i64): Promise<i64>;

type Spot = { x: i64; y: i64 };

class Person {
  greeting: string;

  constructor(
    private readonly name: string,
    public age: i64,
    readonly nick?: string,
    private visits = 0,
    plain = 3,
  ) {
    this.greeting = `${this.name}/${name} ${plain}`;
    this.age += plain;
  }

  visit(): string {
    this.visits += 1;
    this.age++;
    return `${this.greeting} ${this.age} ${this.nick ?? "none"} ${this.visits}`;
  }
}

export function people(age: i64): string {
  const a = new Person("Mina", age % 1000);
  const b = new Person("Jun", 1, "J", 5, 6);
  a.visit();
  return `${a.visit()} ${b.visit()} ${b.nick ?? ""}`;
}

class Holder<T> {
  constructor(
    private value: T,
    readonly spots: Spot[],
    private readonly on: (x: T) => i64,
  ) {}

  put(value: T): i64 {
    this.value = value;
    return this.on(this.value) + this.spots.length;
  }

  get(): T {
    return this.value;
  }
}

export function holders(n: i64): string {
  const a = new Holder(1, [{ x: 1, y: 2 }], (x) => x * 2);
  const b = new Holder("a", [], (s) => s.length);
  const c = new Holder({ x: n % 50, y: 1 }, [], (p) => p.x + p.y);
  return `${a.put(n % 50)} ${b.put("abc")} ${c.put({ x: 4, y: 4 })} ${a.get()} ${b.get()} ${c.get().x}`;
}

class NotFound extends Error {
  constructor(readonly path: string, public tries: i64 = 1) {
    const text = `no ${path}`;
    super(text);
    this.name = "NotFound";
    this.tries += 1;
  }
}

class Moved extends NotFound {
  hops = 2;

  constructor(readonly path: string, readonly to: string) {
    super(path.toUpperCase(), 10);
    this.hops += this.tries;
  }
}

export function errors(b: boolean): string {
  try {
    if (b) throw new NotFound("/a");
    throw new Moved("/b", "/c");
  } catch (e) {
    if (e instanceof Moved) return `${e.message} ${e.path} ${e.to} ${e.hops} ${e.tries} ${e.name}`;
    if (e instanceof NotFound) return `${e.message} ${e.path} ${e.tries}`;
    return "";
  }
}

class Money {
  private constructor(readonly cents: i64) {}

  static of(whole: i64): Money {
    return new Money((whole % 1000) * 100);
  }

  plus(other: Money): Money {
    return new Money(this.cents + other.cents);
  }
}

export function money(n: i64): i64 {
  return Money.of(n).plus(Money.of(2)).cents;
}

class Job {
  constructor(private readonly id: i64, private done = false) {}

  async run(): Promise<string> {
    const got = await askLater(this.id);
    this.done = got > 3;
    return `${this.id} ${this.done}`;
  }
}

export async function jobs(n: i64): Promise<string> {
  const a = new Job(n);
  const b = new Job(5, true);
  return `${await a.run()} ${await b.run()}`;
}
