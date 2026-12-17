function big(n: i64): i64 {
  let x = 1;
  for (let i = 0; i < n; i++) {
    x = x * 3;
  }
  return x;
}

export function pow3(n: i64): i64 {
  return big(n * 4 + 1);
}

export function addEdge(n: i64): i64 {
  const max = 9223372036854775807;
  return max - 10 + n;
}

export function subEdge(n: i64): i64 {
  const min = -9223372036854775807 - 1;
  return min + 3 - n;
}

export function negEdge(n: i64): i64 {
  const min = -9223372036854775807 - 1;
  return -(min + n);
}

export function mulEdge(n: i64): i64 {
  const min = -9223372036854775807 - 1;
  return min * (n - 2);
}

export function wrapRem(n: i64): i64 {
  const min = -9223372036854775807 - 1;
  return min % (n - 2);
}

export function counter(n: i64): i64 {
  let x = 9223372036854775800;
  let k = 0;
  while (k < n) {
    x += 1;
    k++;
  }
  return x;
}

export function shlEdge(n: i64): i64 {
  return (n + 1) << 62;
}

export function shlCount(n: i64): i64 {
  return 3 << (n + 60);
}

export function shrCount(n: i64): i64 {
  return 1000 >> (n - 2);
}

export function truncEdge(n: i64): i64 {
  return toI64(9223372036854775000.0 + toF64(n) * 1000.0);
}

export function truncNaN(n: i64): i64 {
  const z = toF64(n - n);
  return toI64(z / z);
}
