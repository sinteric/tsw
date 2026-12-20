type Op = (a: i64, b: i64) => i64;

class Calc {
  op: Op;
  name: string;
  constructor(op: Op, name: string) {
    this.op = op;
    this.name = name;
  }
  run(a: i64, b: i64): i64 {
    return this.op(a, b);
  }
}

function add(a: i64, b: i64): i64 {
  return a + b;
}

function apply(f: (x: i64) => i64, n: i64): i64 {
  return f(n) + f(n + 1);
}

function makeAdder(k: i64): (x: i64) => i64 {
  return (x) => x + k;
}

export function calcs(a: i64, b: i64): i64 {
  const ops: Op[] = [add, (x, y) => x * y, (x, y) => x - y];
  let s: i64 = 0;
  for (const o of ops) {
    s = s + o(a, b);
  }
  const c = new Calc((x, y) => x * 10 + y, "ten");
  const m = ops[1];
  return s + c.run(a, b) + (m !== null ? m(2, 3) : 0);
}

export function counts(n: i64): i64 {
  let total: i64 = 0;
  const r = apply((x) => {
    total = total + x;
    return x * 2;
  }, n);
  return r * 1000 + total;
}

export function adders(n: i64): i64 {
  const f = makeAdder(n);
  const g: ((x: i64) => i64) | null = n > 3 ? makeAdder(1) : null;
  let r = f(1);
  if (g !== null) {
    r = r + g(100);
  }
  return r;
}

declare function getNum(k: i64): i64;
declare function applyNow(f: (x: i64) => i64): i64;
declare function later(f: () => i64): void;

type Pick = { name: string; score: (x: i64) => i64; extra: ((x: i64) => i64) | null };

function best(picks: Pick[], x: i64): i64 {
  let top: i64 = -1;
  for (const p of picks) {
    let s = p.score(x);
    const e = p.extra;
    if (e !== null) {
      s = s + e(x);
    }
    if (s > top) {
      top = s;
    }
  }
  return top;
}

export function records(x: i64): i64 {
  const base: i64 = 3;
  const picks: Pick[] = [
    { name: "a", score: (v) => v * base, extra: null },
    { name: "b", score: getNum, extra: (v) => v - base },
  ];
  return best(picks, x);
}

function twice<T>(f: (x: T) => T, x: T): T {
  return f(f(x));
}

export function generic(x: i64): i64 {
  const inc = (v: i64): i64 => v + 1;
  return twice(inc, x) + twice((v: i64): i64 => v * 2, x);
}

export function callbacks(n: i64): i64 {
  const xs: i64[] = [n, n + 3, n - 2, 7];
  const dbl: (x: i64) => i64 = (x) => x * 2;
  const big: (x: i64) => boolean = (x) => x > n;
  const cmp: (a: i64, b: i64) => i64 = (a, b) => b - a;
  const add: (a: i64, b: i64) => i64 = (a, b) => a + b;
  const ys = xs.map(dbl).filter(big);
  ys.sort(cmp);
  return ys.reduce(add, 0) * 100 + (ys[0] ?? 0);
}

function fact(f: (k: i64) => i64, k: i64): i64 {
  return k <= 1 ? 1 : k * f(k - 1);
}

function loop(k: i64): i64 {
  return fact(loop, k);
}

export function recursive(n: i64): i64 {
  return loop(n % 15);
}

class Counter {
  n: i64 = 0;
  each(xs: i64[], f: (x: i64) => void): void {
    for (const x of xs) {
      f(x);
    }
  }
  sum(xs: i64[]): i64 {
    this.each(xs, (x) => {
      this.n = this.n + x;
    });
    return this.n;
  }
}

export function methods(n: i64): i64 {
  const c = new Counter();
  let seen: i64 = 0;
  c.each([n, 2, 3], (x) => {
    seen = seen + x;
  });
  return c.sum([n, 1]) * 1000 + seen;
}

export function hosts(n: i64): i64 {
  const k: i64 = n;
  const add = (x: i64): i64 => x + k;
  const f: (x: i64) => i64 = (x) => add(x) * 2;
  later(() => f(1));
  return applyNow(f) + applyNow(add);
}

export function nested(n: i64): i64 {
  let a: i64 = 0;
  const step = (x: i64): void => {
    a = a + x;
  };
  const outer: (x: i64) => i64 = (x) => x + 1;
  function_call_helper(n, (x) => {
    step(x);
    step(outer(x));
  });
  return a;
}

function function_call_helper(n: i64, f: (x: i64) => void): void {
  for (let i: i64 = 0; i < n % 5; i++) {
    f(i);
  }
}
