declare class Signal<T> {
  get(): T;
  set(v: T): void;
}

declare function signal<T>(v: T): Signal<T>;
declare function later(f: () => i64): void;

type Counter = { name: string; value: Signal<i64> };

class Meter<T> {
  cur: Signal<T>;
  reads: i64 = 0;

  constructor(v: T) {
    this.cur = signal(v);
  }

  read(): T {
    this.reads += 1;
    return this.cur.get();
  }

  close(): void {
    drop(this.cur);
  }
}

function bump(s: Signal<i64>, by: i64): i64 {
  s.set(s.get() + by);
  return s.get();
}

function swapIn<T>(s: Signal<T>, v: T): T {
  const old = s.get();
  s.set(v);
  return old;
}

export function counts(n: i64): i64 {
  const s = signal(n);
  const c: Counter = { name: "c", value: signal<i64>(1) };
  for (let i = 0; i < 3; i++) {
    bump(s, i);
    bump(c.value, n);
  }
  const t = s.get() * 10 + c.value.get();
  drop(s);
  drop(c.value);
  return t;
}

export function rates(n: i64): f64 {
  const s = signal(toF64(n) * 0.5);
  const old = swapIn(s, 2.25);
  const now = s.get();
  drop(s);
  return old + now;
}

export function flags(n: i64): boolean {
  const s = signal(n > 2);
  const old = swapIn<boolean>(s, !s.get());
  const now = s.get();
  drop(s);
  return old !== now;
}

export function meters(n: i64): i64 {
  const m = new Meter(n);
  const f = new Meter<boolean>(n > 1);
  let t = m.read() + m.read() + m.reads;
  if (f.read()) {
    t += 100;
  }
  m.close();
  f.close();
  return t;
}

export function keptSignal(n: i64): i64 {
  const k = n + 1;
  later(() => {
    const s = signal(k);
    const v = bump(s, 5);
    drop(s);
    return v;
  });
  return n;
}
