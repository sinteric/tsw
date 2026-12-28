declare function loadNum(k: i64): Promise<i64>;
declare function later(f: () => i64): void;
declare function applyNow(f: (x: i64) => i64): i64;

function counter(from: i64): () => i64 {
  let n = from;
  return () => {
    n += 1;
    return n;
  };
}

export function apart(k: i64): string {
  const a = counter(k);
  const b = counter(10);
  return [a(), a(), b(), a(), b()].join();
}

function gauge(): { up: (by: i64) => void; read: () => i64 } {
  let level: i64 = 0;
  return {
    up: (by) => {
      level += by;
    },
    read: () => level,
  };
}

export function shared(k: i64): string {
  const p = gauge();
  const q = gauge();
  p.up(k);
  p.up(2);
  q.up(1);
  return `${p.read()} ${q.read()}`;
}

function memoize<A, R>(f: (a: A) => R): (a: A) => R {
  const seen = new Map<A, { value: R }>();
  return (a) => {
    const had = seen.get(a);
    if (had) return had.value;
    const value = f(a);
    seen.set(a, { value });
    return value;
  };
}

export function calledOnce(n: i64): string {
  let calls = 0;
  const square = memoize((x: i64): i64 => {
    calls += 1;
    return x * x;
  });
  let sum: i64 = 0;
  for (let i = 0; i < 9; i++) sum += square((i % 3) + (n % 5));
  return `${sum} ${calls}`;
}

function once<T>(make: () => T): () => T {
  let made: { value: T } | null = null;
  return () => {
    made ??= { value: make() };
    return made.value;
  };
}

export function madeOnce(n: i64): string {
  const log: string[] = [];
  const text = once(() => {
    log.push("made");
    return `n${n}`;
  });
  return `${text()} ${text()} ${log.length}`;
}

type Listener<S> = (now: S, before: S) => void;

interface Store<S> {
  get(): S;
  set(change: (s: S) => S): void;
  subscribe(f: Listener<S>): () => void;
}

function createStore<S>(start: S): Store<S> {
  let state = start;
  let next = 0;
  const listeners = new Map<i64, Listener<S>>();
  return {
    get: () => state,
    set(change) {
      const before = state;
      state = change(state);
      listeners.forEach((f) => f(state, before));
    },
    subscribe(f) {
      const id = next++;
      listeners.set(id, f);
      return () => {
        listeners.delete(id);
      };
    },
  };
}

export function stored(n: i64): string {
  const store = createStore({ count: n, label: "x" });
  const log: string[] = [];
  const stop = store.subscribe((s, p) => {
    log.push(`${p.count}->${s.count}`);
  });
  store.set((s) => ({ ...s, count: s.count + 1 }));
  store.set((s) => ({ ...s, count: 3, label: `${s.label}y` }));
  stop();
  store.set((s) => ({ ...s, count: 0 }));
  return `${log.join()} ${store.get().count} ${store.get().label}`;
}

class Tally {
  total: i64 = 0;
  constructor(readonly step: i64) {}
  adder(): (x: i64) => i64 {
    return (x) => {
      this.total += x * this.step;
      return this.total;
    };
  }
}

export function ownThis(n: i64): i64 {
  const t = new Tally(n % 1000);
  const f = t.adder();
  const g = t.adder();
  f(1);
  g(2);
  return f(3) * 10 + t.total;
}

export function eachRound(n: i64): string {
  const fs: (() => i64)[] = [];
  for (let i = 0; i < 4; i++) {
    fs.push(() => i);
    if (i === 1) continue;
    fs.push(() => {
      i += 10;
      return i;
    });
  }
  for (let j = n % 100, k = 1; k < 3; k++) {
    let own = j;
    fs.push(() => {
      own += k;
      return own;
    });
    fs.push(() => {
      own += 100;
      return own;
    });
  }
  outer: for (let a = 0; a < 3; a++) {
    for (let b = 0; b < 3; b++) {
      fs.push(() => a * 10 + b++);
      if (b > a) continue outer;
    }
  }
  for (let m = 0; m < 3; ) {
    fs.push(() => m);
    m += 1;
  }
  let w = 0;
  while (w < 2) {
    fs.push(() => w);
    w += 1;
  }
  let late = 0;
  while (late < 2) {
    late += 1;
    fs.push(() => late);
  }
  return [...fs.map((f) => f()), ...fs.map((f) => f())].join();
}

export function changedWhileLooping(n: i64): string {
  const steps: (() => void)[] = [];
  const seen: i64[] = [];
  for (let i = 0; i < 6; i++) {
    const skip = (): void => {
      i += 1;
    };
    steps.push(skip);
    if (i % 3 === n % 3) skip();
    seen.push(i);
  }
  steps.forEach((f) => f());
  return seen.join();
}

export function curried(n: i64): string {
  const add = (a: i64) => {
    let t = a % 1000;
    return (b: i64) => {
      t += b;
      return (c: i64) => {
        t += c;
        return t;
      };
    };
  };
  const one = add(n);
  const two = one(2);
  return [two(3), one(5)(1), two(3), add(n)(0)(0)].join();
}

export function localNames(n: i64): string {
  let depth = 0;
  let deepest = 0;
  function enter(): i64 {
    depth += 1;
    if (depth > deepest) deepest = depth;
    return depth;
  }
  const leave = (): void => {
    depth -= 1;
  };
  function down(k: i64): void {
    enter();
    if (k > 0) down(k - 1);
    leave();
  }
  const all = { enter, leave, down };
  all.down(n % 7 < 0 ? 0 : n % 7);
  all.enter();
  return `${depth} ${deepest}`;
}

export function changedParameter(n: i64): string {
  const from = (k: i64) => () => k++;
  const f = from(n);
  f();
  return `${f()} ${f()}`;
}

export function keysOf(n: i64): string {
  function* ids(name: string): Generator<string> {
    for (let i = 0; ; i++) yield `${name}${i}`;
  }
  const next = (name: string): (() => string) => {
    const from = ids(name);
    return () => {
      const got = from.next();
      return got.done ? "" : got.value;
    };
  };
  const a = next("a");
  const b = next(`b${n}.`);
  return [a(), b(), a(), a(), b()].join();
}

export async function acrossWaits(n: i64): Promise<string> {
  const next = counter(n);
  let sum: i64 = 0;
  const load = async (k: i64): Promise<i64> => {
    sum += k;
    const got = await loadNum(k);
    sum += got;
    return sum;
  };
  const jobs = [load];
  const said: string[] = [];
  for (let i = 0; i < 3; i++) {
    const before = next();
    try {
      for (const job of jobs) said.push(`${before}:${await job(n + i)}`);
    } catch {
      said.push(`none ${sum}`);
    }
    jobs.push(async (k) => {
      i += await loadNum(k);
      return i;
    });
    if (jobs.length > 3) break;
  }
  return `${said.join()} ${next()} ${sum}`;
}

export function worksOutFirst(n: i64): i64 {
  const next = counter(n);
  const got = next();
  later(() => got + 1);
  return applyNow((x) => x + got) + next();
}
