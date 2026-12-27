import * as words from "./words.ts";
import { f32 } from "./words.ts";

type Shown = { rows: string[]; size: i64; first: string };

export function shown(n: i64): string {
  const rows = words.rows((n % 5) * (n % 5));
  const size = words.size(rows);
  const first = rows[0] ?? words.first;
  const s: Shown = { rows, size, first };
  return `${s.rows.join()} ${s.size} ${s.first}`;
}

export function made(first: i64): string {
  const Box = new words.Box();
  const size = (rows: string[]): i64 => words.size(rows) + first % 10;
  return `${Box.first} ${size(Box.rows())} ${Box.rows().join()}`;
}

export function deep(n: i64): i64 {
  const again = (k: i64): i64 => (k < 1 ? words.again(3) : again(k - 1));
  return again(n % 20);
}

export function kept(n: i64): i64 {
  const words = [n, 2];
  return words.length;
}

export function halves(n: i64): string {
  const one: f32 = 1.5;
  return `${f32(n)} ${one}`;
}
