const EDGES = [
  0, -0.0, 1, -1, 2, 3.5, -3.5, 0.1, 0.3, 7.5, 1e-7, 5e-324, 1e-310, 2.2250738585072014e-308,
  9007199254740991, 9007199254740992, 9007199254740994, 1e16, 1e300, 1.7976931348623157e308,
  4503599627370495.5, 9223372036854775807.0, 1e19, 1.0e-300,
];

function at(k: i64): number {
  const e = EDGES[(k % 48 + 48) % 48 % 24] ?? 1;
  return (k % 48 + 48) % 48 >= 24 ? -e : e;
}

function text(x: number): string {
  return x === 0 && 1 / x < 0 ? "-0" : `${x}`;
}

export function rest(a: number, b: number): number {
  return a % b;
}

export function edges(): string {
  let out = "";
  for (let i = 0; i < 24; i++) {
    for (let j = 0; j < 24; j++) {
      out += `${text(at(i) % at(j))} ${text(at(i + 24) % at(j))} `;
    }
  }
  return out;
}

export function single(a: number, b: number): number {
  return toF64(toF32(a) % toF32(b));
}

export function mixed(n: i64, x: number): string {
  let left = 7.5;
  left %= n;
  return `${text(n % x)} ${text(x % n)} ${text(left)} ${text(-7.5 % 2)} ${5.5 % 1}`;
}

export function even(x: number): boolean {
  return x % 2 === 0;
}
