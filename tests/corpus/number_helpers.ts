export function kinds(x: number): string {
  return `${Number.isNaN(x)} ${Number.isFinite(x)} ${Number.isInteger(x)} ${Number.isSafeInteger(x)}`;
}

export function kindsOfHalf(x: number): string {
  return kinds(x / 2) + kinds(x / 0) + kinds(x * 1e300 * 1e300);
}

export function wholeKinds(n: i64): string {
  return `${Number.isNaN(n)} ${Number.isFinite(n)} ${Number.isInteger(n)} ${Number.isSafeInteger(n)}`;
}

export function signs(x: number, n: i64): string {
  return `${Math.sign(x)} ${1 / Math.sign(-x)} ${Math.sign(n)} ${Math.sign(x / 0 - x / 0)}`;
}

export function constants(): string {
  return `${Math.PI} ${Math.E} ${Math.LN2} ${Math.LN10} ${Math.LOG2E} ${Math.LOG10E} ${Math.SQRT2} ${Math.SQRT1_2}`;
}

export function limits(): string {
  const whole: i64 = Number.MAX_SAFE_INTEGER;
  const wide: number = Number.MIN_SAFE_INTEGER;
  return `${whole} ${wide} ${Number.EPSILON} ${Number.MAX_VALUE} ${Number.MIN_VALUE} ${Infinity} ${-Infinity} ${NaN} ${Number.NaN} ${Number.POSITIVE_INFINITY} ${Number.NEGATIVE_INFINITY}`;
}

export function most(a: number, b: number, c: number): string {
  const xs = [a, b, c, -0.0];
  const none: number[] = [];
  return `${Math.max(...xs)} ${Math.min(...xs)} ${Math.max(...none)} ${Math.min(...none)} ${Math.max(0, ...xs)} ${Math.min(...xs, 1, ...none)}`;
}

export function mostWhole(a: i64, b: i64): string {
  const xs = [a, b, 7];
  return `${Math.max(...xs)} ${Math.min(...xs)} ${Math.max(a, ...xs, b)} ${Math.min(0.5, ...xs)}`;
}

export function mostOfNone(n: i64): i64 {
  const xs = [1, 2, 3].filter((x) => x > n);
  return Math.max(...xs);
}

export function mostOfTwo(n: i64): i64 {
  const none: i64[] = [];
  const xs = [1, 2, 3].filter((x) => x > n);
  return Math.min(...none, 5) + Math.max(...xs, ...none, ...[4]) + Math.max(...none, ...xs);
}

export function best(a: number, b: number): number {
  let least = Infinity;
  for (const x of [a, b]) {
    if (x < least) {
      least = x;
    }
  }
  return least;
}

const LARGEST = Number.MAX_SAFE_INTEGER;
const TURN = Math.PI;

export function held(n: i64): string {
  return `${n < LARGEST} ${TURN}`;
}
