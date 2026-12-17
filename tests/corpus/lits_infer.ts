type Kind = "open" | "done";
const START = "open";
function count(k: Kind, n: i64): i64 {
  return k === "open" ? n : n * 2;
}
export function f(n: i64): i64 {
  const k = "done";
  const s = "zz";
  const t = `${s}!`;
  return count(k, n) + count(START, n) + t.length + k.length;
}
export function g(n: i64): string {
  const k = "done";
  const ks: Kind[] = [k, "open"];
  return `${ks.length}` + k + (ks.includes(k) ? "y" : "n");
}
