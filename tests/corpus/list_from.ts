function mk(x: unknown, i: i64): i64 {
  return i * 2;
}

export function made(n: i64): string {
  return Array.from({ length: n % 5 }, mk).join() + `${Array.from({ length: -2 }, () => 1).length}`;
}

export function same(n: i64): string {
  const one = () => n;
  return Array.from({ length: 2 }, one).join();
}
