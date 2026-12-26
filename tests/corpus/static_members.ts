const SCALE = 3;

class Money {
  static readonly #max: i64 = 1000;
  static readonly names = ["won", "cent"] as const;
  static readonly rate: number = 0.5;
  static readonly step = SCALE * 2;
  static readonly double = (n: i64): i64 => 2 * n;
  readonly #cents: i64;

  private constructor(cents: i64) {
    this.#cents = cents;
  }

  static of(cents: i64): Money {
    return new Money(this.#clamp(cents));
  }

  static #clamp(n: i64): i64 {
    const top = () => (n > this.#max ? this.#max : n);
    return n < 0 ? 0 : top();
  }

  static sum(...all: Money[]): Money {
    return Money.of(all.reduce((s, m) => s + m.#cents, 0));
  }

  static async later(k: i64): Promise<Money> {
    const got = await askLater(k);
    return Money.of(got);
  }

  static count(from: i64): i64 {
    return from <= 0 ? 0 : 1 + this.count(from - Money.step);
  }

  of(): string {
    return `${this.#cents} ${Money.names[1]} ${Money.rate * 3}`;
  }

  plus(other: Money): Money {
    return Money.sum(this, other);
  }
}

class Tree<T> {
  readonly value: T;
  readonly kids: Tree<T>[];

  private constructor(value: T, kids: Tree<T>[]) {
    this.value = value;
    this.kids = kids;
  }

  static leaf<V>(value: V): Tree<V> {
    return new Tree<V>(value, []);
  }

  static join<V>(value: V, ...kids: Tree<V>[]): Tree<V> {
    return new Tree(value, kids);
  }

  size(): i64 {
    return this.kids.reduce((s, k) => s + k.size(), 1);
  }
}

class Refused extends Error {
  static readonly codes: Record<string, i64> = { late: 1, small: 2 };

  static because(name: string): Refused {
    return new Refused(`${name} ${this.codes[name] ?? 0}`);
  }
}

class Again extends Refused {
  static twice(name: string): string {
    return `${this.because(name).message} ${Again.because(name).message}`;
  }
}

declare function askLater(k: i64): Promise<i64>;

export function money(a: i64, b: i64): string {
  const all = [a, b, 7].map((n) => Money.of(n % 5000));
  const total = Money.sum(...all, Money.of(1));
  return `${total.of()} ${total.plus(Money.of(3)).of()} ${Money.names.join("/")}`;
}

export function shadowed(a: i64): i64 {
  const run = (Money: { of: i64; step: i64 }) => Money.of + Money.step;
  return run({ of: a % 100, step: 1 }) + Money.step + Money.double(4);
}

export function counted(n: i64): i64 {
  return Money.count(n % 500);
}

export function trees(n: i64): string {
  const t = Tree.join("a", Tree.leaf("b"), Tree.join(`${n}`, Tree.leaf("c")));
  return `${t.size()} ${t.kids.map((k) => k.value).join(",")}`;
}

export function refused(n: i64): string {
  return `${Again.twice(n % 2 === 0 ? "late" : "none")}`;
}

export async function waits(k: i64): Promise<string> {
  const m = await Money.later(k % 50);
  return m.of();
}
