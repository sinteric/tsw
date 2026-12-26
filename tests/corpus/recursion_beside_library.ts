const codes: Record<string, i64> = { late: 1, small: 2 };

export function code(name: string): i64 {
  return codes[name] ?? codes[`${name}e`] ?? 0;
}

export function halves(n: i64): i64 {
  return n <= 1 ? 0 : 1 + halves(idiv(n, 2));
}
