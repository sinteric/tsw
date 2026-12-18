type Box = { x: i64 };

function growBoxes(xs: Box[], base: i64): Box {
  for (let i = 0; i < 16; i++) {
    xs.push({ x: base + i });
  }
  return { x: base + 100 };
}

function growInts(xs: i64[], base: i64): i64 {
  for (let i = 0; i < 16; i++) {
    xs.push(base + i);
  }
  return base + 100;
}

function growNullable(xs: (i64 | null)[], base: i64): i64 | null {
  for (let i = 0; i < 16; i++) {
    xs.push(i % 2 === 0 ? base + i : null);
  }
  return base % 2 === 0 ? base + 50 : null;
}

export function pushSide(n: i64): i64 {
  const xs: Box[] = [];
  xs.push(growBoxes(xs, n));
  let sum = 0;
  for (const b of xs) {
    sum += b.x;
  }
  return sum * 31 + xs.length;
}

export function pushNullableSide(n: i64): i64 {
  const xs: (i64 | null)[] = [];
  xs.push(growNullable(xs, n));
  let sum = 0;
  for (const v of xs) {
    sum = sum * 3 + (v ?? -1);
  }
  return sum;
}

export function setAndUpdateSide(n: i64): i64 {
  const xs: i64[] = [n, n + 1];
  xs[0] = growInts(xs, n);
  xs[1] += growInts(xs, n + 20);
  let sum = 0;
  for (const v of xs) {
    sum += v;
  }
  return sum * 17 + (xs[0] ?? 0) + (xs[1] ?? 0);
}
