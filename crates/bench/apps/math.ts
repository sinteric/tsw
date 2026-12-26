export function sin(n: i64): number {
  let sum = 0.5;
  for (let i = 0; i < n; i++) {
    sum += Math.sin(sum + i);
  }
  return sum;
}

export function tan(n: i64): number {
  let sum = 0.5;
  for (let i = 0; i < n; i++) {
    sum = Math.tan(sum + i);
  }
  return sum;
}

export function atan2(n: i64): number {
  let sum = 0.5;
  for (let i = 0; i < n; i++) {
    sum = Math.atan2(sum, i - 50);
  }
  return sum;
}

export function log(n: i64): number {
  let sum = 0.5;
  for (let i = 0; i < n; i++) {
    sum = Math.log(sum * sum + i + 1);
  }
  return sum;
}

export function exp(n: i64): number {
  let sum = 0.5;
  for (let i = 0; i < n; i++) {
    sum = Math.exp(-sum);
  }
  return sum;
}

export function power(n: i64): number {
  let sum = 0.5;
  for (let i = 0; i < n; i++) {
    sum = (sum + 1) ** 1.7;
    sum = sum > 100 ? 0.5 : sum;
  }
  return sum;
}

export function square(n: i64): number {
  let sum = 0.5;
  for (let i = 0; i < n; i++) {
    sum = (sum - 1.5) ** 2 / 3;
  }
  return sum;
}

export function sides(n: i64): number {
  let sum = 0.5;
  for (let i = 0; i < n; i++) {
    sum = Math.hypot(sum, 3) / 2;
  }
  return sum;
}

export function hex(n: i64): number {
  let sum = 0;
  for (let i = 0; i < n; i++) {
    sum += (i * 7919).toString(16).length;
  }
  return sum;
}

export function binary(n: i64): number {
  let sum = 0;
  for (let i = 0; i < n; i++) {
    sum += (i / 8).toString(2).length;
  }
  return sum;
}

export function precision(n: i64): number {
  let sum = 0;
  for (let i = 0; i < n; i++) {
    sum += (i / 7).toPrecision(5).length;
  }
  return sum;
}

export function exponential(n: i64): number {
  let sum = 0;
  for (let i = 0; i < n; i++) {
    sum += (i / 7).toExponential(5).length;
  }
  return sum;
}
