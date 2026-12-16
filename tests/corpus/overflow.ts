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
