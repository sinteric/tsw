type Size = "small" | "large" | "medium";
export function sorts(n: i64): string {
  const xs = ["b", "a\u{1F600}", "a\uFFFD", "a", "", "B", `${n}`];
  const all: Size[] = ["small", "large", "medium"];
  const kept = xs.toSorted();
  const sorted = [...new Set(["z", "y", "z"])].sort();
  xs.sort();
  const by: Record<string, i64> = { b: 1, a: 2 };
  return `${xs.join()} ${kept.length} ${all.sort().join()} ${sorted.join()} ${Object.keys(by).sort().join()}`;
}
