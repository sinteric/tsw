function part(n: i64): i64 | null { if (n > 7) throw new Error("p"); return n > 3 ? n : null; }
export function f(n: i64): i64 {
  let x: i64 | null = null;
  try { x = part(n); } catch { x = -1; }
  if (x === null) return 0;
  return x;
}
export function g(n: i64): i64 {
  let x: i64 | null = 5;
  try { x = null; x = part(n); x = 3; } catch { return x ?? -7; }
  return x + 1;
}
export function h(n: i64): i64 {
  let x: i64 | null = 5;
  try { x = part(n); } finally { x = x ?? 1; }
  return x;
}
export function k(n: i64): i64 {
  const x = part(n);
  try { if (x === null) throw new Error("no"); } catch { return -3; }
  return x;
}
export function l(n: i64): string {
  let last = "none";
  for (const x of [n, 9, 2]) { try { part(x); last = `${x}`; } catch { continue; } }
  return last;
}
