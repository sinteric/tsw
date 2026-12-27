export function mid(xs: i64[]): i64 { const m = Math.floor(xs.length / 2); return xs[m] ?? 0; }
export function part(s: string, n: number): string { return s.slice(0, n) + s.padStart(n, "-") + "ab".repeat(n) + (s.at(n) ?? ""); }
export function lists(n: number): string {
  const xs = Array.from({ length: n }, (_, i) => i * 2);
  const ys = new Array(n).fill(1);
  ys[n - 1] = 7;
  xs.splice(n / 2, 1);
  return xs.join() + ys.with(n - 1, 5).join() + `${xs.indexOf(2, n - n)}` + xs.slice(n - 2).join();
}
export function digits(x: number, n: number): string { return x.toPrecision(n) + x.toString(n); }
export function day(n: number): string { return Temporal.PlainDate.from("2026-01-31").add({ days: n }).toString(); }
export function key(n: number): boolean { return new Map<number, i64>([[1.5, 2]]).has(n); }
export function changed(n: number): string {
  const xs = [1, 2, 3, 4];
  xs[n] += 1;
  xs[n - 1]++;
  const seen = xs[n];
  if (xs[n] != null) xs[n] = xs[n] * 2;
  return `${xs.join()} ${seen.toString()}`;
}
export function stepped(s: string): string {
  const step = s.length / 4;
  let out = "";
  for (let i = 0; i < s.length; i += step) out += s[i] ?? "?";
  return out + s.slice(-step);
}
export function halves(n: number): string {
  const xs = ["a", "b", "c", "d", "e"];
  const half = Math.round(n);
  const small = toF32(half);
  return `${xs.at(half) ?? "-"} ${xs[small] ?? "-"} ${xs.slice(half / 1, xs.length).join("")} ${xs.indexOf("c", half)}`;
}
export function names(s: string, count: number): string {
  return s.split(",", count).join("|") + (s.codePointAt(count) ?? 0).toString() + s.indexOf("b", count).toString();
}
