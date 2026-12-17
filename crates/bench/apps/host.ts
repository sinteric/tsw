declare function inc(x: i64): i64;

export function add(a: i64, b: i64): i64 {
  return a + b;
}

export function greet(s: string): string {
  return `hi ${s}`;
}

export function ping(n: i64): i64 {
  let x = 0;
  for (let i = 0; i < n; i++) {
    x = inc(x);
  }
  return x;
}
