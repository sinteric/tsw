function fail(m: string): never { throw new Error(m); }
function deep(m: string): never { fail(m + "."); }
export function f(n: i64): i64 {
  if (n > 3) fail("no");
  return n;
}
export function g(n: i64 | null): i64 { return 0; }
export function h(n: i64): i64 {
  const x = n > 3 ? n : null;
  if (x === null) { deep("nul"); }
  return x + 1;
}
export function k(n: i64): i64 {
  const x = n > 3 ? n : fail("tern");
  return x;
}
export function sw(n: i64): string {
  switch (n) { case 1: return "a"; default: return fail("sw"); }
}
class A { v: i64 = 1; die(): never { throw new Error("die"); } go(n: i64): i64 { if (n > 1) { this.die(); } return this.v; } }
export function m(n: i64): i64 { return new A().go(n); }
