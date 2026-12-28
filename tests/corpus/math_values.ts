const F: Record<string, (x: number) => number> = {
  sqrt: Math.sqrt,
  abs: Math.abs,
  half: (x) => x / 2,
};
const OPS = {
  max: (a: number, b: number) => Math.max(a, b),
  floor: Math.floor,
  pow: Math.pow,
} as const;
const LIST: ((x: number) => number)[] = [Math.sin, Math.cos, Math.round];
const root = Math.sqrt;
const P: Record<string, (t: string) => string> = {
  enc: encodeURIComponent,
  dec: decodeURIComponent,
};

export function a(x: f64): f64 {
  return F["abs"]!(x) + F["half"]!(x);
}

export function c(x: f64): f64 {
  return OPS.max(x, 2) + OPS.floor(x) + OPS.pow(x, 2);
}

export function d(x: f64): f64 {
  return LIST.map((f) => f(x)).filter(Number.isFinite).length + Math.floor(root(Math.abs(x)));
}

export function f(s: string): string {
  return (
    P["enc"]!(s) +
    ["a b", s].map(encodeURIComponent).join() +
    `${["1", s]
      .map(parseF64)
      .filter((x) => x !== null)
      .join()}` +
    ["%41"].map(P["dec"]!).join()
  );
}

export function g(x: f64, n: i64): string {
  const m = Math.floor;
  const own = [n, 2].map(Math.sqrt).map(Math.round);
  return `${m(x)} ${own.join()} ${[x, 2.4].map(Math.trunc).join()} ${[2, n].map(Math.abs).join()} ${[n, 1].every(Number.isInteger)} ${[x].some(Number.isNaN)} ${[2, 3].map(Math.pow).join()} ${Math.abs(x)}`;
}

export function h(s: string): string {
  try {
    return [s].map(decodeURIComponent).join();
  } catch (e) {
    return e instanceof Error ? e.name : "?";
  }
}

class Shape {
  round = Math.round;
  readonly by: (x: number) => number;
  constructor(by: (x: number) => number) {
    this.by = by;
  }
  go(x: number): number {
    return this.round(x) + this.by(x);
  }
}

export function k(x: f64): f64 {
  return (
    new Shape(Math.ceil).go(x) + new Shape(Math.floor).go(x) + (x > 1 ? Math.sin : Math.ceil)(1)
  );
}
