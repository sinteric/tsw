type Row = { name: string; n: i64 };
type Show<T> = (row: T, index: number) => string;
const halved = (x: number): number => x / 2;
function quarter(x: number | null): number { return x === null ? -1 : x / 4; }
function seven(): i64 { return 7; }
function each<T>(rows: readonly T[], show: Show<T>): string { return rows.map(show).join(); }
export function a(n: i64): string { return each([{ name: "a", n }, { name: "b", n: 2 }], (r: Row, i) => `${r.name}${i / 2}`); }
export function b(xs: i64): string {
  const all: i64[] = [xs, 1, 2];
  const own = (x: number, i: number): string => `${x / 2}:${i}`;
  const by = (a: number, b: number): number => a - b;
  return [all.map(halved).join(), all.map(own).join(), all.toSorted(by).join(), all.map(quarter).join(), all.map((x: number, i: number) => x / 3 + i).join(), `${all.some((x: number) => x > 0.5)}`, all.filter((x: number) => x > 1.5).join()].join(" ");
}
export function c(): string {
  const log: string[] = [];
  const note = (x: number): void => { log.push(x.toFixed(1)); };
  const xs: i64[] = [4, 5];
  xs.forEach(note);
  xs.forEach((x: number, i: number) => { log.push(`${x / 2 + i}`); });
  new Map<string, i64>([["a", 3]]).forEach(note);
  const some: (i64 | null)[] = [1, null];
  return log.join() + some.map(quarter).join();
}
export function d(): string {
  const fs: (() => number)[] = [seven, () => seven(), () => 2];
  const gs: ((n: i64) => number)[] = [halved];
  return fs.map((f) => f() / 2).join() + gs.map((g) => g(3)).join();
}
export function e(xs: string): i64 { const total = [1, 2, 3].reduce((s: i64, x: number) => s + toI64(x), 0); return total + xs.length; }
export function f(n: i64): number { const xs: i64[] = [n]; return xs.map(halved)[0]!; }
type Of = (n: i64) => number;
type Step = { name: string; by: (n: i64, at: i64) => number };
function applied(f: Of, n: i64): number { return f(n); }
export function g(n: i64, k: number): string {
  const all: Of[] = [(x: number) => x * k, (x: number): number => x / 2, (x: i64): i64 => x + 1, halved];
  const steps: Step[] = [{ name: "a", by: (x: number, i: number) => x / 2 + i }, { name: "b", by: (x) => x }];
  return `${all.map((f) => f(n)).join()} ${steps.map((s, i) => `${s.name}${s.by(n, i)}`).join()} ${applied((x: number) => x - k, n)}`;
}
export function h(n: i64): number {
  let own: Of = (x: number) => x + 0.5;
  if (n > 2) own = (x: number) => x / 4;
  return own(n);
}
export function numbered(n: i64): string {
  const rows = [{ title: "a", hours: n }, { title: "b", hours: 3 }];
  const by = (x: { hours: number }): number => x.hours / 2;
  return rows.map((r, i: number) => `${i + 1}. ${r.title} ${(i / 2).toFixed(1)}`).join("; ") + `${by({ hours: n })}`;
}
