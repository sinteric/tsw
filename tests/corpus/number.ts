type Line = { price: number; qty: i64 };

function total(lines: Line[]): number {
  let sum: number = 0;
  for (let i = 0; i < lines.length; i++) {
    const l = lines[i] ?? { price: 0, qty: 0 };
    sum += l.price * toF64(l.qty);
  }
  return sum;
}

export function bill(p: number, q: i64): number {
  const lines: Line[] = [
    { price: p, qty: q },
    { price: 2, qty: 3 },
    { price: p / 4, qty: 1 },
  ];
  return total(lines);
}

export function grow(x: number): number {
  let y: number = x;
  y += 1;
  y++;
  y = 2 * y - 3;
  y = y * 10 / 4;
  return -y + 100;
}

export function sign(x: number): i64 {
  if (x > 0) {
    return 1;
  }
  if (x < 0) {
    return -1;
  }
  return 0;
}

export function clamp(x: number, lo: number, hi: number): number {
  return x < lo ? lo : x > hi ? hi : x;
}

export function mean(n: i64): number {
  const xs: number[] = [];
  for (let i = 0; i < n; i++) {
    xs.push(toF64(i) * 1.5 + 1);
  }
  let s: number = 0;
  for (let i = 0; i < xs.length; i++) {
    s += xs[i] ?? 0;
  }
  return n > 0 ? s / toF64(n) : 0;
}

export function label(x: number): string {
  return `${x} -> ${x * 3} (${x === 0})`;
}

export function round(x: number): i64 {
  return toI64(x + 0.5);
}
