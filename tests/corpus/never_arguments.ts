type Result<T> = { ok: true; value: T } | { ok: false; error: string };
type Box<T> = { value: T | null; n: i64 };
const fail = (error: string): Result<never> => ({ ok: false, error });
function parse(n: i64): Result<i64> {
  if (n < 0) return fail("negative");
  return { ok: true, value: n * 2 };
}
function names(n: i64): Result<string[]> {
  const bad = fail(`bad ${n}`);
  if (n % 2 === 0) return bad;
  return { ok: true, value: ["a", "b"] };
}
function read(r: Result<never>): i64 {
  if (r.ok) return r.value;
  return r.error.length;
}
function empty(): Box<never> {
  return { value: null, n: 3 };
}
function wide(b: Box<string>): string {
  return b.value ?? "none";
}
export function a(n: i64): string {
  const p = parse(n);
  const q = names(n);
  const list: Result<i64>[] = [p, fail("x"), parse(n - 5)];
  const all = list.map((r) => (r.ok ? `${r.value}` : r.error)).join(",");
  return `${p.ok ? p.value : p.error} ${q.ok ? q.value.length : q.error} ${read(fail("four"))} ${all} ${empty().n}`;
}
