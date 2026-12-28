type Bounds = readonly [i64, i64];
const ALL: Bounds[] = [
  [1, 4],
  [2, 9],
];
export function flat(k: i64): string {
  const xs: (string | i64 | string[])[] = ["a", k, ["b", "c"]];
  return `${xs.flatMap((x) => x).join()} ${ALL.flatMap((x) => x).join()} ${ALL.flatMap(([a, b]) => [a + b]).join()}`;
}

type Part = string | readonly string[] | null;
export function some(k: i64): string {
  const parts: Part[] = ["a", null, ["b", "c"], k > 1 ? "d" : []];
  const names = parts.flatMap((p) => p ?? []);
  const pairs = [1, 2, k].flatMap((n) => [n, n * 2]);
  return `${names.join()} ${pairs.join()}`;
}
