type YearMonth = `${number}-${number}`;
type Column = `col-${"a" | "b"}-${i64}`;
type Slot = "none" | `slot${i64}`;
declare class Cell<T> {
  get(): T;
  set(v: T): void;
}
declare function cell<T>(v: T): Cell<T>;

const HOLIDAYS: Record<YearMonth, i64> = { "2024-1": 3, "2024-12": 5 };

export function tally(n: i64): string {
  const all: Record<YearMonth, i64> = { "1-1": 1, [`${n}-2`]: 2 };
  all[`${n}-3`] = 3;
  all["1-1"] = (all["1-1"] ?? 0) + 10;
  const key: YearMonth = `${n}-2`;
  all[key] ??= 9;
  delete all["2-2"];
  let out = Object.entries(all)
    .map(([k, v]) => `${k}=${v}`)
    .join();
  for (const k of Object.keys(all)) out += ` ${k} ${all[k] ?? -1}`;
  return `${out} ${Object.hasOwn(all, key)} ${HOLIDAYS["2024-1"]!} ${HOLIDAYS[key] ?? 0}`;
}

export function spreads(n: i64): string {
  const base: Record<Column, string> = { "col-a-1": "x" };
  const more: Record<Column, string> = { ...base, [`col-b-${n}`]: "y" };
  const plain: Record<string, string> = { ...more, other: "z" };
  return JSON.stringify(more) + JSON.stringify(plain);
}

export function some(n: i64): string {
  const all: Partial<Record<Slot, i64>> = {};
  all.none = n;
  all[`slot${n}`] = 2;
  if (n > 1) delete all.none;
  const { none = -1 } = { none: all.none };
  return `${JSON.stringify(all)}${none}`;
}

function read(text: string): string {
  const got = parseJson<{ all: Record<YearMonth, i64>; some: Partial<Record<Slot, i64>> }>(text);
  if (!got.ok) return "no";
  const all: Record<YearMonth, i64> = got.value.all;
  const some: Partial<Record<Slot, i64>> = got.value.some;
  return `${JSON.stringify(all)}${JSON.stringify(some)}${Object.values(got.value.all).length}`;
}
export function reads(): string {
  return [
    read('{"all": {"1-1": 1, "x": 2, "3-4": 5}, "some": {"none": 1, "slot": 2, "slot-3": 3}}'),
    read('{"all": {"1-1": "a"}, "some": {}}'),
    read('{"all": {"1-1": 1, "1-1": 2}, "some": {}}'),
    read('{"all": {}, "some": {"slot1": null}}'),
  ].join("|");
}

export function crosses(n: i64): string {
  const c = cell<Record<YearMonth, i64>>({ "1-1": n, [`${n}-0.5`]: 2 });
  const s = cell<Partial<Record<Slot, string>>>({ [`slot${n}`]: "a" });
  const months: Record<YearMonth, i64> = c.get();
  const slots: Partial<Record<Slot, string>> = s.get();
  return JSON.stringify(months) + JSON.stringify(slots);
}

function groupBy<T, K extends string>(all: T[], key: (item: T) => K): Record<K, T[]> {
  const out = {} as Record<K, T[]>;
  for (const x of all) (out[key(x)] ??= []).push(x);
  return out;
}
function monthOf(n: i64): YearMonth {
  return `2024-${n % 3}`;
}
export function groups(n: i64): string {
  const byMonth: Record<YearMonth, i64[]> = groupBy([1, 2, 3, n], monthOf);
  const byName: Record<string, i64[]> = groupBy([1, 2, 3, n], (x) => (x > 2 ? "big" : `n${x}`));
  const grouped = Object.groupBy([1, 2, n], monthOf);
  const made: Record<YearMonth, i64> = Object.fromEntries([1, n].map((x) => [monthOf(x), x]));
  return (
    JSON.stringify(byMonth) +
    JSON.stringify(byName) +
    (grouped["2024-1"] ?? []).join() +
    JSON.stringify(made)
  );
}
