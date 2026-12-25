function plainStep(x: i64): i64 {
  if (x < 0) {
    return 0;
  }
  return x % 7 + 1;
}

function throwingStep(x: i64): i64 {
  if (x < 0) {
    throw new Error("below zero");
  }
  return x % 7 + 1;
}

function nullStep(x: i64): i64 | null {
  if (x < 0) {
    return null;
  }
  return x % 7 + 1;
}

export function plain(n: i64, k: i64): i64 {
  let c = k;
  for (let i = 0; i < n; i++) {
    c += plainStep(i);
  }
  return c;
}

export function mayThrow(n: i64, k: i64): i64 {
  let c = k;
  for (let i = 0; i < n; i++) {
    c += throwingStep(i);
  }
  return c;
}

export function mayBeNull(n: i64, k: i64): i64 {
  let c = k;
  for (let i = 0; i < n; i++) {
    const x = nullStep(i);
    if (x === null) {
      return -1;
    }
    c += x;
  }
  return c;
}

export function tried(n: i64, k: i64): i64 {
  let c = k;
  for (let i = 0; i < n; i++) {
    try {
      c += throwingStep(i);
    } catch (e) {
      c += 1;
    }
  }
  return c;
}

export function finished(n: i64, k: i64): i64 {
  let c = k;
  for (let i = 0; i < n; i++) {
    try {
      c += throwingStep(i);
    } finally {
      c += 1;
    }
  }
  return c;
}

export function thrown(n: i64, k: i64): i64 {
  let c = k;
  for (let i = 0; i < n; i++) {
    try {
      c += throwingStep(-1 - i);
    } catch (e) {
      c += 1;
    }
  }
  return c;
}

function throwingTree(n: i64): i64 {
  if (n < 0) {
    throw new Error("below zero");
  }
  if (n < 2) {
    return 1;
  }
  return throwingTree(n - 1) + throwingTree(n - 2);
}

function plainTree(n: i64): i64 {
  if (n < 0) {
    return -1;
  }
  if (n < 2) {
    return 1;
  }
  return plainTree(n - 1) + plainTree(n - 2);
}

export function treePlain(n: i64, k: i64): i64 {
  return plainTree(20 + k);
}

export function treeMayThrow(n: i64, k: i64): i64 {
  return throwingTree(20 + k);
}
