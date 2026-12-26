class Counter {
  #n: i64 = 0;
  n: i64 = 100;
  #log: string[] = [];
  #last: { at: i64 } | null = null;
  readonly #step: i64;
  #on: (n: i64) => i64;

  constructor(step: i64, on: (n: i64) => i64) {
    this.#step = step;
    this.#on = on;
  }

  #note(text: string): void {
    this.#log.push(`${text}${this.#n}`);
    this.#last = { at: this.#n };
  }

  up(): Counter {
    this.#n += this.#step;
    this.#n++;
    this.#note("up");
    return this;
  }

  same(other: Counter): boolean {
    return other.#n === this.#n && other.#log.length === this.#log.length;
  }

  take(other: Counter | null): i64 {
    return other === null ? -1 : other.#n + (other.#last?.at ?? -2);
  }

  all(): string {
    const tail = () => this.#log.map((l) => `${l}/${this.#n}`).join(",");
    return `${this.#last?.at ?? -1} ${tail()} ${this.#on(this.#n)} ${this.n}`;
  }

  async later(k: i64): Promise<i64> {
    const got = await askLater(k);
    this.#n += got;
    this.#note("late");
    return this.#n;
  }
}

class Stack<T> {
  #items: T[] = [];

  push(x: T): Stack<T> {
    this.#items.push(x);
    return this;
  }

  pop(): T | null {
    return this.#items.pop() ?? null;
  }

  get(i: i64): T | null {
    return this.#items[i];
  }

  put(i: i64, x: T): void {
    this.#items[i] = x;
  }

  size(): i64 {
    return this.#items.length;
  }
}

class NoStock extends Error {
  #left: i64;

  constructor(left: i64) {
    super(`only ${left} left`);
    this.#left = left;
  }

  left(): i64 {
    return this.#left;
  }
}

declare function askLater(k: i64): Promise<i64>;

export function counts(n: i64): string {
  const c = new Counter(n % 7, (x) => x * 2);
  const d = new Counter(1, (x) => x - n % 10);
  c.up().up();
  d.up();
  return `${c.all()} ${d.all()} ${c.same(d)} ${c.same(c)} ${c.take(d)} ${c.take(null)}`;
}

export function stacks(n: i64): string {
  const s = new Stack<string>().push("a").push(`${n}`).push("c");
  const top = s.pop() ?? "none";
  s.put(0, "z");
  return `${top} ${s.get(0) ?? "none"} ${s.get(5) ?? "none"} ${s.size()}`;
}

export function errors(n: i64): i64 {
  try {
    throw new NoStock(n);
  } catch (e) {
    return e instanceof NoStock ? e.left() + e.message.length : -1;
  }
}

export async function waits(n: i64): Promise<string> {
  const c = new Counter(2, (x) => x);
  const got = await c.up().later(n % 9);
  return `${got} ${c.all()}`;
}
