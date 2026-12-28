type YM = `${number}-${number}`;
interface Row {
  id: `r${i64}`;
  at: YM | null;
}
declare function cell<T>(x: T): Cell<T>;
declare class Cell<T> {
  get(): T;
  set(x: T): void;
}
export function c(n: i64): string {
  const k = cell<YM>(`${n}-1`);
  k.set("2-2");
  const y: YM = k.get();
  return y;
}
export function rows(n: i64): string {
  const k = cell<Row[]>([
    { id: `r${n}`, at: null },
    { id: "r1", at: `${n}-2` },
  ]);
  return k
    .get()
    .map((r) => r.id + (r.at ?? "none"))
    .join();
}
export function maps(n: i64): string {
  const k = cell<Map<YM, YM>>(new Map<YM, YM>([["1-1", `${n}-2`]]));
  return [...k.get()].map(([a, b]) => a + b).join();
}
export function kinds(n: i64): string {
  const k = cell<YM | i64 | null>(n);
  const x = k.get();
  k.set(`${n}-1`);
  const y = k.get();
  return `${typeof x} ${y === null ? "null" : y}`;
}
function len<T extends { length: i64 }>(x: T): i64 {
  return x.length;
}
export function lens(n: i64): i64 {
  const a: YM = `${n}-1`;
  return len<YM>(a) + len(a);
}
export function long(n: i64): string {
  const p = "1".repeat(20000) + "-" + "2".repeat(20000);
  const y = p as YM;
  return String(y.length + n);
}
export function longbad(n: i64): string {
  const p = "1".repeat(20000) + "." + "2".repeat(20000);
  const y = p as YM;
  return String(y.length + n);
}
