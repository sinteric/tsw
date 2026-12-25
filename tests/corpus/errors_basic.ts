export function f(n: i64): i64 {
  try {
    if (n > 2) { throw new Error("big " + `${n}`); }
    return n;
  } catch (e) {
    return -1;
  }
}
export function g(n: i64): string {
  try {
    if (n > 2) { throw new Error(`big ${n}`); }
    return "ok";
  } catch (e) {
    if (e instanceof Error) { return e.message + "|" + e.name; }
    return String(e);
  }
}
export function h(n: i64): string {
  try { return part(n); } catch (e) { return `${e}`; } 
}
function part(n: i64): string {
  if (n === 1) throw new Error();
  if (n === 2) throw new Error("");
  if (n < 0) throw new Error("neg");
  return "p" + part(n - 3);
}
export function un(n: i64): i64 { if (n > 5) throw new Error("un" + String(n)); return n; }
