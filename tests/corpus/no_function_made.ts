type Op = (n: i64) => i64;

function twice(op: Op | null, n: i64): i64 {
  return op === null ? n : op(op(n));
}

export function run(n: i64): i64 {
  return twice(null, n) + 1;
}
