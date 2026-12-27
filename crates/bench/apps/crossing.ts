type Count = { name: string; count: i64 };
type Line = { id: i64; day: Temporal.PlainDate };
type Plain = { id: i64; day: string };
type Cell = string | f64 | boolean;
type Told =
  | { kind: "text"; text: string }
  | { kind: "number"; number: f64 }
  | { kind: "flag"; flag: boolean };
type Node = { id: i64; name: string; kids: Node[] };
type Row = { id: i64; name: string; parent: i64 };

declare function counts(n: i64): Map<string, i64>;
declare function countRows(n: i64): Count[];
declare function takeCounts(m: Map<string, i64>): i64;
declare function takeRows(rows: Count[]): i64;
declare function ids(n: i64): Set<i64>;
declare function idList(n: i64): i64[];
declare function lines(n: i64): Line[];
declare function plainLines(n: i64): Plain[];
declare function cells(n: i64): Cell[];
declare function takeCells(cells: Cell[]): i64;
declare function told(n: i64): Told[];
declare function takeTold(cells: Told[]): i64;
declare function tree(n: i64): Node;
declare function takeTree(n: Node): i64;
declare function flat(n: i64): Row[];
declare function takeFlat(rows: Row[]): i64;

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

export function cellsBoth(n: i64): i64 {
  return takeCells(cells(n));
}

export function toldBoth(n: i64): i64 {
  return takeTold(told(n));
}

export function treeBoth(n: i64): i64 {
  return takeTree(tree(n));
}

export function flatBoth(n: i64): i64 {
  return takeFlat(flat(n));
}
