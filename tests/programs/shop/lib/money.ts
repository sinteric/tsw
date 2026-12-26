export type Money = { cents: i64; currency: string };

export type Pair<A, B> = { left: A; right: B };


export const RATE = 3;

export const FREE: Readonly<Money> = { cents: 0, currency: "USD" };

export class TooMuch extends Error {
  cents: i64;

  constructor(cents: i64) {
    super(`too much: ${cents}`);
    this.name = "TooMuch";
    this.cents = cents;
  }
}

export class Purse {
  static made(cents: i64): Purse {
    return new Purse(cents);
  }

  #cents: i64;

  constructor(cents: i64) {
    this.#cents = cents;
  }

  take(cents: i64): i64 {
    if (cents > this.#cents) {
      throw new TooMuch(cents);
    }
    this.#cents -= cents;
    return this.#cents;
  }
}

export function money(cents: i64): Money {
  return { cents, currency: "USD" };
}

export function add(a: Readonly<Money>, b: Readonly<Money>): Money {
  return { ...a, cents: a.cents + b.cents };
}

export function pair<A, B>(left: A, right: B): Pair<A, B> {
  return { left, right };
}

export function text(m: Readonly<Money>): string {
  return `${m.cents} ${m.currency}`;
}
