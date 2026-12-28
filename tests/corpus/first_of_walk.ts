class Lru<K, V> {
  #items = new Map<K, V>();
  constructor(readonly capacity: i64) {}

  get(key: K): V | null {
    const value = this.#items.get(key);
    if (value == null) return null;
    this.#items.delete(key);
    this.#items.set(key, value);
    return value;
  }

  set(key: K, value: V): this {
    this.#items.delete(key);
    this.#items.set(key, value);
    if (this.#items.size > this.capacity) {
      const oldest = this.#items.keys().next().value;
      if (oldest != null) this.#items.delete(oldest);
    }
    return this;
  }

  *[Symbol.iterator](): Generator<[K, V]> {
    yield* this.#items;
  }
}

export function lru(n: i64): string {
  const cache = new Lru<string, i64>(2);
  cache.set("a", 1).set("b", 2);
  cache.get("a");
  cache.set("c", n);
  const [first, second, third] = cache;
  return `${first?.[0] ?? "-"}${first?.[1] ?? 0} ${second?.[0] ?? "-"}${second?.[1] ?? 0} ${third == null}`;
}

export function firstOfMap(n: i64): string {
  const m = new Map<i64, string>([[n, "a"], [n + 1, "b"], [n + 2, "c"]]);
  const [first] = m;
  const [, second] = m.keys();
  const [, , , fourth = "none"] = m.values();
  const [[key, text] = [0, "x"], ...rest] = m.entries();
  return `${first?.[1] ?? ""} ${second ?? 0} ${fourth} ${key}${text} ${rest.length}`;
}

export function firstOfSet(n: i64): string {
  const s = new Set(["x", "y", "z"]);
  if (n % 2 === 0) s.delete("x");
  const [a, b] = s;
  let c = "";
  let d: string | null = null;
  [c = "none", d] = s;
  const [none = "none"] = new Set<string>();
  return `${a ?? ""}${b ?? ""} ${c}${d ?? ""} ${none}`;
}

export function letters(): string {
  const [a, b = "-", c = "-"] = "가😀";
  const [head = "", ...tail] = "hello";
  return `${a ?? ""}${b}${c} ${head.toUpperCase()}${tail.join("")}`;
}

export function goesOn(): string {
  const keys = new Map([["a", 1], ["b", 2], ["c", 3]]).keys();
  const [a, b] = keys;
  const [c, d] = keys;
  return `${a ?? "-"}${b ?? "-"}${c ?? "-"}${d ?? "-"}`;
}

export function closes(n: i64): string {
  const log: string[] = [];
  function* steps(to: i64): Generator<i64> {
    try {
      for (let i = 0; i < to; i++) {
        log.push(`${i}`);
        yield i;
      }
    } finally {
      log.push("end");
    }
  }
  const [a, b] = steps(n % 5 + 1);
  const [] = steps(3);
  const [, ...rest] = steps(3);
  const all = steps(4);
  const [first] = all;
  return `${a ?? -1} ${b ?? -1} ${rest.join("")} ${first ?? -1} ${[...all].length} ${log.join()}`;
}

export function found(): string {
  const [first, second] = "a1 b2 c3".matchAll(/([a-z])(\d)/g);
  return `${first?.[2] ?? ""}${second?.[1] ?? ""}`;
}

function head([first = 0, second = 0]: Set<i64>): i64 {
  return first * 10 + second;
}
export function inParameter(n: i64): i64 { return head(new Set([n % 9, 7, 8])); }

export function values(): string {
  const s = new Set<i64>();
  const none = s.values().next().value;
  s.add(4);
  const it = s.values();
  const one = it.next().value;
  const after = it.next();
  return `${none == null} ${one ?? 0} ${after.done} ${after.value == null}`;
}

export function valueOfList(): i64 {
  const it = [5, 6].values();
  let sum = 0;
  let r = it.next();
  while (!r.done) {
    sum += r.value;
    r = it.next();
  }
  return sum;
}

interface Store<S> {
  get(): S;
  set(update: Partial<S> | ((state: S) => Partial<S>)): void;
}

function createStore<S extends object>(initial: S): Store<S> {
  let state = initial;
  return {
    get: () => state,
    set(update) {
      const patch = typeof update === "function" ? update(state) : update;
      state = { ...state, ...patch };
    },
  };
}

function count<S extends object>(update: Partial<S> | ((state: S) => Partial<S>) | string): i64 {
  if (typeof update === "string") return 1;
  if (typeof update !== "function") return 10;
  return 3;
}

type Counter = { count: i64; label: string };

export function store(n: i64): string {
  const s = createStore<Counter>({ count: n, label: "a" });
  s.set({ label: "b" });
  s.set((c) => ({ count: c.count + 1 }));
  const kinds = [count<Counter>("x"), count<Counter>({ count: 1 }), count<Counter>(() => ({}))];
  return `${s.get().count}${s.get().label} ${kinds.join()}`;
}

type Outcome = { ok: true; value: i64; note: string } | { ok: false; value: string; note?: string };

function shown(o: Outcome): string {
  const value: string | i64 = o.value;
  return `${typeof value} ${value} ${o.note ?? "none"}`;
}

export function byFlag(n: i64): string {
  const good: Outcome = { ok: true, value: n, note: "fine" };
  return [shown(good), shown({ ok: false, value: "bad" })].join("; ");
}
