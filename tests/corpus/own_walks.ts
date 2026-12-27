declare function loadNum(n: i64): Promise<i64>;

class Cache<K, V> {
  #items = new Map<K, V>();
  readonly size: i64;
  constructor(size: i64) {
    this.size = size;
  }
  put(k: K, v: V): void {
    this.#items.delete(k);
    this.#items.set(k, v);
    for (const old of this.#items.keys()) {
      if (this.#items.size <= this.size) {
        break;
      }
      this.#items.delete(old);
    }
  }
  *[Symbol.iterator](): Generator<[K, V]> {
    yield* this.#items;
  }
}

class Steps {
  asked = 0;
  note: string | null = "note";
  constructor(readonly n: i64) {}
  *[Symbol.iterator]() {
    this.note = null;
    for (let i = 0; i < this.n; i++) {
      this.asked++;
      yield i;
    }
  }
  sum(): i64 {
    let t = 0;
    for (const x of this) {
      t += x;
    }
    return t;
  }
}

function* twice(s: Steps): Generator<i64> {
  yield* s;
  yield* s;
}

export function cached(a: i64, b: i64): string {
  const c = new Cache<string, i64>(2);
  c.put("a", a);
  c.put("b", b);
  c.put("c", a + 1);
  c.put("b", 7);
  let out = "";
  for (const [k, v] of c) {
    out += `${k}=${v};`;
  }
  return `${out} ${[...c].map(([k]) => k).join()} ${new Map(c).get("b") ?? 0}`;
}

export function walked(n: i64): string {
  const s = new Steps(Math.abs(n % 6));
  const lists: i64[][] = [[...s], Array.from(s), Array.from(s, (x) => x * 2), [...new Set(s)], [...twice(s)], [9, ...s, 9]];
  return `${JSON.stringify(lists)} ${s.sum()} ${s.asked} ${Math.max(-1, ...s)}`;
}

export function leftEarly(n: i64): string {
  const s = new Steps(100);
  let out = "";
  for (const x of s) {
    if (x > n) {
      break;
    }
    out += `${x} `;
  }
  return `${out}${s.asked}`;
}

export function inside(n: i64): i64 {
  const s = new Steps(Math.abs(n % 5));
  let t = 0;
  for (const a of s) {
    for (const b of s) {
      t += a * b;
    }
  }
  return t * 1000 + s.asked;
}

class Tree {
  readonly kids: Tree[] = [];
  constructor(readonly name: string) {}
  add(t: Tree): Tree {
    this.kids.push(t);
    return this;
  }
  *[Symbol.iterator](): Generator<string> {
    yield this.name;
    for (const kid of this.kids) {
      yield* kid;
    }
  }
}

export function tree(n: i64): string {
  const root = new Tree("root").add(new Tree("a").add(new Tree(`${n}`))).add(new Tree("b"));
  return [...root].join(">");
}


export async function waited(n: i64): Promise<string> {
  const c = new Cache<i64, string>(3);
  c.put(1, "a");
  c.put(n, "b");
  let out = "";
  for (const [k, v] of c) {
    const got = await loadNum(k);
    out += `${got}${v} `;
  }
  return `${out}${[...c].length}`;
}

class Checked {
  closed = 0;
  constructor(readonly names: string[]) {}
  *[Symbol.iterator](): Generator<string> {
    try {
      for (const name of this.names) {
        if (name === "") {
          throw new RangeError("an empty name");
        }
        yield name;
      }
    } finally {
      this.closed++;
    }
  }
}

export function checked(n: i64): string {
  const c = new Checked(["a", "b", n > 5 ? "" : "c", "d"]);
  let out = "";
  try {
    for (const name of c) {
      out += name;
      if (name === "b" && n < 0) {
        break;
      }
    }
  } catch (e) {
    out += e instanceof RangeError ? `(${e.message})` : "?";
  }
  return `${out} ${c.closed}`;
}

export function byName(n: i64): string {
  const all: Record<string, Checked> = { x: new Checked(["p", `${n}`]), y: new Checked([]) };
  const out: string[] = [];
  for (const c of Object.values(all)) {
    out.push(...c);
  }
  const lengths = [all["x"]!, all["y"]!].map((c) => [...c].length);
  return `${out.join()} ${lengths.join()}`;
}
