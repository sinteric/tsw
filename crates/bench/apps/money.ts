export function show(n: i64, k: i64): i64 {
  const d = decimal("1234.50");
  let c = k;
  for (let i = 0; i < n; i++) {
    c += d.toString().length;
  }
  return c;
}

export function rounded(n: i64, k: i64): i64 {
  const d = decimal("1234.5678");
  let c = k;
  for (let i = 0; i < n; i++) {
    c += d.round(2).toString().length;
  }
  return c;
}

export function fixedKept(n: i64, k: i64): i64 {
  const d = decimal("1234.50");
  let c = k;
  for (let i = 0; i < n; i++) {
    c += d.toFixed(2).length;
  }
  return c;
}

export function fixedRounded(n: i64, k: i64): i64 {
  const d = decimal("1234.5678");
  let c = k;
  for (let i = 0; i < n; i++) {
    c += d.toFixed(2).length;
  }
  return c;
}

export function fixedPadded(n: i64, k: i64): i64 {
  const d = decimal("1234");
  let c = k;
  for (let i = 0; i < n; i++) {
    c += d.toFixed(2).length;
  }
  return c;
}

export function fixedF64(n: i64, k: i64): i64 {
  const x = 1234.5678;
  let c = k;
  for (let i = 0; i < n; i++) {
    c += x.toFixed(2).length;
  }
  return c;
}

export function fixedPlaces(n: i64, k: i64): i64 {
  const d = decimal("1234.5678");
  let c = k;
  for (let i = 0; i < n; i++) {
    const p = places(2 + k);
    if (p === null) {
      return -1;
    }
    c += d.toFixed(p).length;
  }
  return c;
}

export function fixedF64Wide(n: i64, k: i64): i64 {
  const x = 1234.5678;
  let c = k;
  for (let i = 0; i < n; i++) {
    c += x.toFixed(28).length;
  }
  return c;
}

export function fixedF64Places(n: i64, k: i64): i64 {
  const x = 1234.5678;
  let c = k;
  for (let i = 0; i < n; i++) {
    const p = places(2 + k);
    if (p === null) {
      return -1;
    }
    c += x.toFixed(p).length;
  }
  return c;
}
