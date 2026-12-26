type Count = { name: string; count: i64 };
type Line = { id: i64; day: Temporal.PlainDate };
type Plain = { id: i64; day: string };

declare function counts(n: i64): Map<string, i64>;
declare function countRows(n: i64): Count[];
declare function takeCounts(m: Map<string, i64>): i64;
declare function takeRows(rows: Count[]): i64;
declare function ids(n: i64): Set<i64>;
declare function idList(n: i64): i64[];
declare function lines(n: i64): Line[];
declare function plainLines(n: i64): Plain[];

export function mapIn(n: i64): i64 {
  return counts(n).size;
}

export function rowsIn(n: i64): i64 {
  return countRows(n).length;
}

export function rowsToMap(n: i64): i64 {
  return new Map(countRows(n).map((r): [string, i64] => [r.name, r.count])).size;
}

export function mapBoth(n: i64): i64 {
  return takeCounts(counts(n));
}

export function rowsBoth(n: i64): i64 {
  return takeRows(countRows(n));
}

export function setIn(n: i64): i64 {
  return ids(n).size;
}

export function listToSet(n: i64): i64 {
  return new Set(idList(n)).size;
}

export function datesIn(n: i64): i64 {
  return lines(n).length;
}

export function datesFromText(n: i64): i64 {
  return plainLines(n).map((p): Line => ({ id: p.id, day: Temporal.PlainDate.from(p.day) })).length;
}
