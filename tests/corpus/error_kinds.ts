class OutOfStock extends RangeError {
  readonly left: i64;
  constructor(left: i64) {
    super(`only ${left} left`);
    this.left = left;
  }
}

class Refused extends TypeError {
  name = "Refused";
}

function check(n: i64): i64 {
  if (n === 0) throw new Error("zero");
  if (n === 1) throw new RangeError("one");
  if (n === 2) throw new TypeError("two");
  if (n === 3) throw new OutOfStock(n);
  if (n === 4) throw new Refused("four");
  if (n === 5) throw new RangeError();
  return n * 2;
}

function kind(e: unknown): string {
  if (e instanceof OutOfStock) return `stock ${e.left}`;
  if (e instanceof RangeError) return "range";
  if (e instanceof TypeError) return "type";
  return e instanceof Error ? "error" : "none";
}

export function tried(n: i64): string {
  try {
    return `${check(n % 7)}`;
  } catch (e) {
    const text = e instanceof Error ? `${e.name}: ${e.message}` : "";
    return `${kind(e)} ${text}`;
  }
}

export function thrown(n: i64): i64 {
  return check(n);
}

export function dates(text: string): string {
  try {
    return Temporal.PlainDate.from(text).toString();
  } catch (e) {
    if (e instanceof RangeError) return `bad date ${e.name}`;
    return "other";
  }
}

export function noFields(): string {
  const d = Temporal.PlainDate.from("2026-12-27");
  try {
    return d.with({}).toString();
  } catch (e) {
    return e instanceof TypeError ? e.name : "other";
  }
}

export function held(n: i64): string {
  const all: RangeError[] = [new RangeError("a"), new OutOfStock(n)];
  const both: Error[] = [...all, new TypeError("t")];
  return both.map((e) => `${e.name} ${e.message} ${kind(e)}`).join(",");
}
