const TEXTS = [
  "0", "ff", "FF", "-ff", "7f", "zz", "Zz9", "10", "102", "  1a ", "+a", "", "-", "0x1f", "1_0", "8",
  "7fffffffffffffff", "8000000000000000", "-8000000000000000", "-8000000000000001",
  "1111111111111111111111111111111111111111111111111111111111111111",
  "00000000000000000000000000000000000000000000000000000000000000000000001", "1.5", "가", "9g",
];

export function inBase(i: i64, base: i64): string {
  const at = Math.abs(i % 25);
  const from = 2 + Math.abs(base % 35);
  return `${parseI64(TEXTS[at] ?? "", from) ?? "no"}`;
}

export function hex(s: string): i64 | null {
  return parseI64(s, 16);
}

export function wrongBase(base: i64): string {
  return `${parseI64("10", base) ?? "no"}`;
}

export function thereAndBack(n: i64, base: i64): boolean {
  const by = 2 + Math.abs(base % 35);
  return parseI64(n.toString(by), by) === n;
}

export function color(s: string): string {
  const parts = [0, 2, 4].map((at) => parseI64(s.slice(at, at + 2), 16) ?? 0);
  return parts.join(",");
}

export function colors(i: i64): string {
  return ["ff8000", "00ff7f", "123", "zz00zz"].map(color)[Math.abs(i % 4)] ?? "";
}

export function byDecimal(s: string): i64 | null {
  return parseI64(s, 10) === parseI64(s) ? parseI64(s) : -1;
}
