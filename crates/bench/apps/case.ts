declare function lower(s: string): string;

function title(i: i64, k: i64): string {
  if (k > 0 && i % k === 0) {
    return `우유 사기 ${i} MILK`;
  }
  return `Task ${i}: Buy Milk and Bread`;
}

export function plain(n: i64, k: i64): i64 {
  let c = 0;
  for (let i = 0; i < n; i++) {
    if (title(i, k).includes("mil")) {
      c += 1;
    }
  }
  return c;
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

export function ownLower(n: i64, k: i64): i64 {
  let c = 0;
  for (let i = 0; i < n; i++) {
    if (title(i, k).toLowerCase().includes("mil")) {
      c += 1;
    }
  }
  return c;
}
