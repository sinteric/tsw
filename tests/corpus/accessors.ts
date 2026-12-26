type Reading = { at: i64; note: string | null };

class Box {
  #w: i64;
  h: i64;
  reads: i64 = 0;
  #last: Reading | null = null;
  #names: string[] = [];

  constructor(w: i64, h: i64) {
    this.#w = w;
    this.h = h;
    this.w = w + 1;
  }

  get w(): i64 {
    this.reads++;
    return this.#w;
  }

  set w(to) {
    this.#names.push(`w${to}`);
    this.#w = to < 0 ? 0 : to;
  }

  get area() {
    return this.w * this.h;
  }

  get last(): Reading | null {
    return this.#last;
  }

  set last(to: Reading | null) {
    this.#last = to;
  }

  get names(): string[] {
    return this.#names;
  }

  get half() {
    return this.h / 2;
  }

  set half(to: number) {
    this.h = Math.trunc(to) === to ? 2 * this.h : this.h;
  }

  get show(): (n: i64) => string {
    const w = this.#w;
    return (n) => `${n}:${w}`;
  }

  get wide(): boolean {
    return this.#w > this.h;
  }
}

class Late extends Error {
  days: i64;

  constructor(days: i64) {
    super(`late by ${days}`);
    this.days = days;
  }

  get text(): string {
    return `${this.message}, ${this.weeks}w`;
  }

  get weeks(): i64 {
    return idiv(this.days, 7);
  }
}

class VeryLate extends Late {
  get worst(): boolean {
    return this.weeks > 3;
  }
}

class Cell<T> {
  #all: T[];

  constructor(first: T) {
    this.#all = [first];
  }

  get value(): T | null {
    return this.#all.at(-1) ?? null;
  }

  set value(to: T | null) {
    if (to !== null) {
      this.#all.push(to);
    }
  }

  get count(): i64 {
    return this.#all.length;
  }
}

export function reads(w: i64, h: i64): string {
  const b = new Box(w % 1000, h % 1000);
  const { area, w: again } = b;
  return `${area} ${again} ${b.reads} ${b.wide} ${b.names.join(",")} ${b.show(3)}`;
}

export function changes(w: i64, n: i64): string {
  const b = new Box(w % 1000, 4);
  b.w += n % 100;
  b.w++;
  b.w -= 2;
  b.half = 1.5;
  b.half *= 2;
  b.half **= 2;
  b.names.push("end");
  return `${b.w} ${b.reads} ${b.h} ${b.half} ${b.names.join(",")}`;
}

export function missing(n: i64): string {
  const b = new Box(1, 2);
  const out: string[] = [];
  out.push(`${b.last?.at ?? -1}`);
  b.last ??= { at: n, note: null };
  b.last ??= { at: 5, note: "no" };
  const last = b.last;
  if (last !== null) {
    last.note ??= "set";
    out.push(`${last.at} ${last.note}`);
  }
  out.push(b.last?.note ?? "none");
  return out.join(";");
}

export function errors(days: i64): string {
  try {
    if (days % 2 === 0) {
      throw new Late(days % 100);
    }
    throw new VeryLate(days % 100);
  } catch (e) {
    if (e instanceof VeryLate) {
      return `${e.text} ${e.worst}`;
    }
    return e instanceof Late ? e.text : "?";
  }
}

export function cells(n: i64): string {
  const a = new Cell<i64>(n);
  a.value = 7;
  a.value = null;
  const b = new Cell("x");
  b.value = `${a.value ?? 0}`;
  const rows = [b, new Cell("y")];
  return `${a.count} ${rows.map((r) => `${r.value ?? "-"}${r.count}`).join(",")}`;
}
