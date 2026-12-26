function near(x: number): string {
  return x.toPrecision(12);
}

export function powers(x: number, y: number): string {
  return `${near(x ** 2)} ${near(x ** 0.5)} ${near(x ** y)} ${near(Math.pow(x, y))} ${near(2 ** x)} ${near((-x) ** 3)}`;
}

export function wholePowers(n: i64): string {
  const small = n % 7;
  return `${small ** 3} ${2 ** small} ${2 ** 10} ${10 ** 3 / 7} ${near(small ** -2)} ${(-2) ** 3}`;
}

const KIB = 2 ** 10;

export function constantPower(n: i64): number {
  return (n % 1000) * KIB;
}

export function logs(x: number): string {
  return `${near(Math.log(x))} ${near(Math.log2(x))} ${near(Math.log10(x))} ${near(Math.log1p(x))} ${Math.log2(8)} ${Math.log10(1000)}`;
}

export function exps(x: number): string {
  return `${near(Math.exp(x))} ${near(Math.expm1(x))} ${near(Math.exp(-x / 9))} ${near(Math.sinh(x))} ${near(Math.cosh(x))} ${near(Math.tanh(x))}`;
}

export function angles(x: number, y: number): string {
  return `${near(Math.sin(x))} ${near(Math.cos(x))} ${near(Math.tan(x))} ${near(Math.atan(x))} ${near(Math.atan2(x, y))} ${near(Math.asin(x / 9))} ${near(Math.acos(x / 9))}`;
}

export function inverse(x: number): string {
  return `${near(Math.asinh(x))} ${near(Math.acosh(x))} ${near(Math.atanh(x / 9))} ${near(Math.cbrt(x))}`;
}

export function sides(x: number, y: number): string {
  const all = [x, y, 1];
  return `${near(Math.hypot(x, y))} ${near(Math.hypot(...all))} ${Math.hypot()} ${near(Math.hypot(x))} ${near(Math.hypot(x, y, 2, 3))}`;
}

export function wholeAngles(n: i64): string {
  const turn = n % 100;
  return `${near(Math.sin(turn))} ${near(Math.cos(turn * 1000000007))} ${near(Math.sqrt(Math.abs(turn)))} ${near(Math.pow(turn, 2))}`;
}

export function singles(x: number): string {
  const y = toF32(x / 9);
  const root: f32 = Math.cbrt(y);
  const grown: f32 = y ** 2;
  return `${toF64(root).toPrecision(5)} ${toF64(grown).toPrecision(5)} ${toF64(Math.sin(y)).toPrecision(5)}`;
}

export function edges(): string {
  const xs = [0, -0.0, 1, -1, Infinity, -Infinity, NaN, 5e-324];
  const out: string[] = [];
  for (const x of xs) {
    for (const y of xs) {
      out.push(`${x ** y} ${Math.atan2(x, y).toPrecision(9)} ${Math.hypot(x, y)}`);
    }
    out.push(`${Math.sin(x)} ${Math.tan(x).toPrecision(9)} ${Math.log(x)} ${Math.expm1(x).toPrecision(9)} ${Math.cbrt(x).toPrecision(9)}`);
    out.push(`${1 / Math.sin(x)} ${1 / Math.cbrt(x)} ${1 / Math.sinh(x)} ${1 / Math.asinh(x)} ${1 / Math.atan(x)}`);
  }
  return out.join("\n");
}

export function far(seed: i64): string {
  const out: string[] = [];
  let left = seed & 0xffffff;
  for (let i = 0; i < 40; i++) {
    left = (left * 1103515245 + 12345) & 0x7fffffff;
    const x = (left - 1073741824) * 2 ** (left % 900);
    out.push(near(Math.sin(x)));
    out.push(near(Math.cos(x)));
  }
  return out.join(" ");
}

type Spot = { size: number };

export function raised(x: number, n: i64): string {
  let y = x;
  y **= 2;
  let whole = 3;
  whole **= n % 5;
  const spot: Spot = { size: x };
  spot.size **= 3;
  const xs = [x, 1.5];
  xs[1] **= 2;
  let single = toF32(x);
  single **= 2;
  let maybe: number | null = n > 0 ? x : null;
  if (maybe !== null) {
    maybe **= 2;
  }
  return `${near(y)} ${near(whole)} ${near(spot.size)} ${xs[1] ?? 0} ${toF64(single).toPrecision(5)} ${near(maybe ?? 0)}`;
}

export function raisedOutside(i: i64): number {
  const xs = [2, 1.5];
  xs[i] **= 2;
  return xs[0]! + xs[1]!;
}
