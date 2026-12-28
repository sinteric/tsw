const FUNCTIONS: Record<string, (...args: number[]) => number> = {
  max: Math.max,
  min: Math.min,
  round: (x = 0, digits = 0) => Math.round(x * 10 ** digits) / 10 ** digits,
  count: (...xs) => xs.length,
  first: (a = 1, ...more) => a * 100 + more.length,
  none: () => 7,
};

function join(sep: string, ...parts: string[]): string {
  return parts.join(sep);
}
function half(x: number = 8): number {
  return x / 2;
}
type Log = (tag: string, ...parts: string[]) => string;

const LOGS: Log[] = [
  join,
  (tag, a = "-", b = "+") => `${tag}:${a}${b}`,
  (tag) => tag,
  () => "none",
  (...all) => all.join("|"),
  (tag, ...rest) => `${tag}${rest.length}`,
];

export function call(name: string, args: number[]): number {
  const f = FUNCTIONS[name];
  if (!f) return -1;
  return f(...args) + f(1, 2, 3) + f(2.5, ...args);
}
export function formulas(n: number): string {
  const out: string[] = [];
  for (const name of ["max", "min", "round", "count", "first", "none", "zip"]) {
    out.push(`${name}=${call(name, [n, 1.25])}/${call(name, [])}`);
  }
  return out.join(" ");
}
export function logs(a: string): string {
  return LOGS.map((f) => `[${f("t")},${f("t", a)},${f("t", a, "x", "y")}]`).join(";");
}
function apply(f: (...xs: number[]) => number, xs: number[]): number {
  return f(...xs);
}
export function named(n: number): string {
  const local = (x: number = 3, ...ys: number[]) => x + ys.length * n;
  let k = 0;
  const seen = (...xs: number[]) => {
    k += xs.length;
    return k;
  };
  const both = apply(local, []) + apply(local, [1, 2, 3]);
  return `${apply(half, [])} ${apply(half, [n])} ${both} ${apply(seen, [1, 2])} ${apply(seen, [1])} ${k} ${apply(Math.max, [n, 4])}`;
}
export function narrower(n: number): string {
  const total = (...xs: number[]) => xs.reduce((a, b) => a + b, 0);
  const two: (a: number, b: number) => number = total;
  const pair: (a: number, ...more: number[]) => number = total;
  const zero: () => number = total;
  const noop: (...args: string[]) => void = () => {};
  noop("a", "b");
  const list = [two(n, 1), pair(n), pair(n, 2, 3), zero()];
  return list.join(",");
}
export function generic(n: number): string {
  function wrap<A, R>(f: (...args: A[]) => R): (...args: A[]) => R {
    return (...args) => f(...args);
  }
  const f = wrap((...xs: string[]) => xs.length + n);
  const g = wrap((...xs: number[]) => Math.max(...xs));
  return `${f("a", "b")} ${f()} ${g(1, n)}`;
}

export function keepsCounting(a: i64): string {
  let total = a % 100;
  const add: (...xs: i64[]) => i64 = (first = 5, ...more) => {
    total += first + more.length;
    return total;
  };
  const once = [add(), add(1), add(1, 2, 3)];
  total = 0;
  return `${once.join(" ")} ${add(2, 9)} ${total}`;
}
