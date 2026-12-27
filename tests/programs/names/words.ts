export function rows(n: i64): string[] {
  return Array.from({ length: n }, (_, i) => `row ${i}`);
}

export function size(xs: readonly string[]): i64 {
  return xs.length;
}

export const first = "first";

export class Box {
  first: string = first;
  size: i64 = size(rows(2));

  rows(): string[] {
    return rows(this.size + 1);
  }
}

export function again(n: i64): i64 {
  return n < 1 ? 0 : 1 + again(n - 1);
}

export function f32(n: i64): string {
  const half: f32 = toF32(n) / 2.0;
  return `${half}`;
}
