export function changes(n: i64, m: i64): string {
  const words = ["a", "b", "c", "b", "", "d", "a", "e"];
  const pick = (from: i64, step: i64): string => {
    const out: string[] = [];
    for (let i = 0; i < from; i++) out.push(words[(i * step) % 8] ?? "");
    return out.join(step % 2 === 0 ? "\n" : "\r\n");
  };
  const size = (k: i64): i64 => (k < 0 ? 0 : k % 9);
  const lines = diffLines(pick(size(n), 1), pick(size(m), 3 + size(n)));
  return lines.map((d) => `${d.kind}:${d.text}`).join("|");
}
