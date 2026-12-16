declare function lower(s: string): string;
declare function rows(f: (s: string) => i64): i64;
declare function row(i: i64): string;

function title(i: i64, k: i64): string {
  if (k > 0 && i % k === 0) {
    return `우유 사기 ${i} MILK`;
  }
  return `Task ${i}: Buy Milk and Bread`;
}

export function hostLower(n: i64, k: i64): i64 {
  let c = 0;
  for (let i = 0; i < n; i++) {
    if (lower(title(i, k)).includes("mil")) {
      c += 1;
    }
  }
  return c;
}

export function hostRows(n: i64, k: i64): i64 {
  return rows((s) => (s.toLowerCase().includes("mil") ? 1 : 0)) + n * 0 + k * 0;
}

export function argLength(n: i64, k: i64): i64 {
  return rows((s) => s.length) + n * 0 + k * 0;
}

export function returnLength(n: i64, k: i64): i64 {
  let c = 0;
  for (let i = 0; i < n; i++) {
    c += row(i).length;
  }
  return c + k * 0;
}
