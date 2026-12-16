function page(k: i64, tail: string): string {
  if (k > 0) {
    return "우유와 빵을 사요. ".repeat(100) + tail;
  }
  return "Buy milk and bread. ".repeat(100) + tail;
}

export function length(n: i64, k: i64): i64 {
  const s = page(k, "");
  let c = 0;
  for (let i = 0; i < n; i++) {
    c += s.length;
  }
  return c;
}

export function equal(n: i64, k: i64): i64 {
  const a = page(k, "end");
  const b = page(k, "end");
  let c = 0;
  for (let i = 0; i < n; i++) {
    if (a === b) {
      c += 1;
    }
  }
  return c;
}

export function order(n: i64, k: i64): i64 {
  const a = page(k, "a");
  const b = page(k, "b");
  let c = 0;
  for (let i = 0; i < n; i++) {
    if (a < b) {
      c += 1;
    }
  }
  return c;
}

export function search(n: i64, k: i64): i64 {
  const s = page(k, "needle");
  let c = 0;
  for (let i = 0; i < n; i++) {
    c += s.indexOf("needle");
  }
  return c;
}

export function slices(n: i64, k: i64): i64 {
  const s = page(k, "");
  let c = 0;
  for (let i = 0; i < n; i++) {
    c += s.slice(i % 100, (i % 100) + 50).length;
  }
  return c;
}
