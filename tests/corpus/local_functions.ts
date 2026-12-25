export function count(n: i64): i64 {
  let i = 0;
  do {
    i++;
  } while (i < n);
  return i;
}

export function skipper(n: i64): i64 {
  let i = 0;
  let s = 0;
  do {
    i++;
    if (i % 2 === 0) continue;
    if (i > 7) break;
    s += i;
  } while (i < n);
  return s * 100 + i;
}

export function until(): string {
  let x: string | null = null;
  let n = 0;
  do {
    n++;
    if (n === 3) x = "found";
  } while (x === null);
  return x;
}

export function fact(n: i64): i64 {
  const go = (k: i64): i64 => (k <= 1 ? 1 : k * go(k - 1));
  return n > 15 ? 0 : go(n);
}

export function facts(n: i64): i64 {
  if (n > 15) return 0;
  return go(n);

  function go(k: i64): i64 {
    if (k <= 1) return 1;
    return k * go(k - 1);
  }
}

export function counts(n: i64): i64 {
  let calls = 0;
  function visit(k: i64): void {
    calls++;
    if (k > 0 && k < 20) {
      visit(k - 1);
    }
  }
  visit(n);
  return calls;
}

export function helpers(n: i64): string {
  const prefix = "n=";
  return shown(n);
  function shown(k: i64) {
    return wrap(`${prefix}${k}`);
  }
  function wrap(s: string) {
    return `<${s}>`;
  }
}

export function order(n: i64): i64 {
  function twice(x: i64) {
    return x * 2;
  }
  const four = twice(2);
  function plus(x: i64, y = 4) {
    if (y > 100) return four;
    return x + y;
  }
  return plus(n) + plus(n, 1);
}

export function deep(n: i64): i64 {
  const outer = (a: i64): i64 => {
    const inner = (b: i64): i64 => (b <= 0 ? a : inner(b - 1) + 1);
    return a <= 0 ? inner(2) : outer(a - 1) + inner(1);
  };
  return n > 20 || n < 0 ? 0 : outer(n);
}

export function passed(n: i64): string {
  const go = (k: i64): i64 => (k <= 0 ? 0 : go(k - 1) + 2);
  return [1, 2, n > 9 ? 9 : n].map(go).map((o) => `${o}`).join(",");
}

export function value(n: i64): i64 {
  function triple(x: i64) {
    return x * 3;
  }
  const f = triple;
  const g = (x: i64) => x + 1;
  const h = g;
  return n > 1000 ? 0 : f(n < -1000 ? 0 : n) + h(1);
}

export function plusOver(n: i64): i64 {
  const plus = (x: i64, y = 2) => x + y;
  const go = (k: i64): i64 => (k <= 0 ? plus(1) : go(k - 1) + plus(k));
  return n > 50 ? 0 : go(n);
}
