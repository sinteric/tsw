const INTS: string[] = [
  "0",
  "-0",
  "+7",
  "42",
  "007",
  "-9223372036854775808",
  "9223372036854775807",
  "9223372036854775808",
  "-9223372036854775809",
  "",
  "-",
  "+",
  "1e3",
  " 1",
  "12abc",
  "1.0",
  "99999999999999999999",
];

const FLOATS: string[] = [
  "0",
  "-0",
  "1.5",
  "-2.25",
  ".5",
  "5.",
  ".",
  "",
  "+3",
  "1e3",
  "1E-3",
  "2.5e+10",
  "1e22",
  "1e23",
  "123e21",
  "1e-22",
  "1e-23",
  "0.1",
  "0.30000000000000004",
  "9007199254740992",
  "9007199254740993",
  "90071992547409920",
  "100.50",
  "0000.000",
  "0e999",
  "-0e-999",
  "1e",
  "1e+",
  "e5",
  "1.2.3",
  " 1",
  "Infinity",
  "NaN",
  "0x10",
  "12345678901234567890",
  "1.000000000000000000000001",
  "3.14159265358979",
];

function pick(xs: readonly string[], k: i64): string {
  const n = xs.length;
  return xs[((k % n) + n) % n] ?? "";
}

export function readInt(k: i64): i64 {
  const v = parseI64(pick(INTS, k));
  return v === null ? -1 : v;
}

export function readIntBase(k: i64): i64 {
  return (parseI64(pick(INTS, k)) ?? 77) % 1000;
}

export function readFloat(k: i64): f64 {
  return parseF64(pick(FLOATS, k)) ?? -1;
}

export function readNumber(k: i64): string {
  const v = parseF64(pick(FLOATS, k));
  return v === null ? "none" : `${v}`;
}

export function roundTrip(x: f64): f64 {
  return parseF64(`${x}`) ?? -1;
}

export function intText(n: i64): i64 {
  return parseI64(`${n}`) ?? 0;
}

export function fixed(x: f64): string {
  return `${x.toFixed(1)} ${x.toFixed(4)} ${x.toFixed(7)} ${x.toFixed(12)} ${x.toFixed(17)} ${x.toFixed(25)}`;
}

export function fixedTo(x: f64, k: i64): string {
  const digits = Math.abs(x) < 10 ? 3 : 1;
  const whole = 7;
  const known = `${x.toFixed(digits)} ${x.toFixed(Math.max(0, digits - 2))} ${whole.toFixed(digits)}`;
  return `${known} ${x.toFixed(k)} ${x.toFixed(Math.floor(k / 2))}`;
}

export function fixedAt(x: f64, k: i64): string {
  const p = places(k);
  if (p === null) {
    return `no ${k}`;
  }
  return `${p} ${x.toFixed(p)} ${(x / 7).toFixed(p)}`;
}

export function fixedSmall(x: f64): string {
  const y = x / 1000;
  return `${y.toFixed(0)} ${y.toFixed(2)} ${(-y).toFixed(3)} ${(y * 1e-9).toFixed(28)}`;
}

export function fixedEdges(k: i64): string {
  const xs: f64[] = [
    0.5,
    1.5,
    2.5,
    -0.5,
    -1.5,
    1.005,
    1.045,
    0.000001,
    -0.0001,
    -0,
    1e21,
    1e20,
    123456789012345680000,
    9007199254740993,
    0 / 0,
    1 / 0,
    -1 / 0,
    0.1,
    5e-324,
    999.9999,
    0.95,
  ];
  const n = xs.length;
  const x = xs[((k % n) + n) % n] ?? 0;
  return `${x.toFixed(0)}|${x.toFixed(2)}|${x.toFixed(3)}|${x.toFixed(6)}|${x.toFixed(19)}|${x.toFixed(28)}`;
}

export function price(k: i64): string {
  const v = parseF64(`${k % 100000}.${(k % 100 + 100) % 100}`) ?? 0;
  return (v * 1.1).toFixed(2);
}

export function allInts(): string {
  let out = "";
  for (const t of INTS) {
    const v = parseI64(t);
    out = `${out}${t}=${v === null ? "none" : `${v}`};`;
  }
  return out;
}

export function allFloats(): string {
  let out = "";
  for (const t of FLOATS) {
    const v = parseF64(t);
    const w = parseF64(t);
    out = `${out}${t}=${v === null ? "none" : `${v}`},${w ?? -1};`;
  }
  return out;
}

const EDGES: readonly f64[] = [
  0.5,
  1.5,
  2.5,
  -0.5,
  -1.5,
  1.005,
  1.045,
  0.000001,
  -0.0001,
  0.1,
  0.95,
  999.9999,
  123.456,
  5e-324,
  1e-7,
  4503599627370495.5,
  9007199254740993,
  1e20,
  123456789012345680000,
  1e21,
];

function everyDigits(x: f64): string {
  return `${x.toFixed(0)} ${x.toFixed(1)} ${x.toFixed(2)} ${x.toFixed(3)} ${x.toFixed(4)} ${x.toFixed(5)} ${x.toFixed(6)} ${x.toFixed(7)} ${x.toFixed(8)} ${x.toFixed(9)} ${x.toFixed(10)} ${x.toFixed(11)} ${x.toFixed(12)} ${x.toFixed(13)} ${x.toFixed(14)} ${x.toFixed(15)} ${x.toFixed(16)} ${x.toFixed(17)} ${x.toFixed(18)} ${x.toFixed(19)} ${x.toFixed(20)} ${x.toFixed(21)} ${x.toFixed(22)} ${x.toFixed(23)} ${x.toFixed(24)} ${x.toFixed(25)} ${x.toFixed(26)} ${x.toFixed(27)} ${x.toFixed(28)}`;
}

export function allFixed(): string {
  let out = "";
  for (const x of EDGES) {
    out = `${out}${everyDigits(x)};${everyDigits(-x)};`;
  }
  return out;
}
