export function f(n: i64): string {
  const xs = [1, 2, 3, n];
  let seen = "";
  try {
    xs.forEach((x) => { seen += `${x}`; if (x > 2) throw new Error(`at ${x}`); });
    return seen;
  } catch (e) { return seen + String(e); }
}
export function g(n: i64): i64 {
  const xs = [5, n, 7];
  try { return xs.map((x) => { if (x === 0) throw new Error("z"); return 100 / x; }).length; } catch { return -1; }
}
export function h(n: i64): i64 {
  const inner = (k: i64): i64 => { if (k > 1) throw new Error("inner"); return k; };
  try { return inner(n); } catch { return -2; }
}
export function st(n: i64): string {
  const xs = [3, 1, 2];
  try { xs.sort((a, b) => { if (n > 1) throw new Error("cmp"); return a - b; }); return `${xs[0] ?? 0}`; } catch (e) { return `${e}`; }
}
export function re(n: i64): i64 {
  return [1, 2, n].reduce((a, x) => { if (x > 3) throw new Error("red"); return a + x; }, 0);
}
function call(f: (k: i64) => i64, n: i64): i64 { return f(n) + 1; }
export function hv(n: i64): string {
  let c = 0;
  const add = (k: i64): i64 => { c += k; if (k > 4) throw new Error("add"); return c; };
  try { return `${call(add, n)}`; } catch (e) { return `${e} ${c}`; } finally { c = 0; }
}
function maker(n: i64): () => i64 { return () => { if (n > 3) throw new Error("made"); return n; }; }
export function mk(n: i64): i64 { const f = maker(n); try { return f(); } catch (e) { return -9; } }
function make2(): () => never { return () => { throw new Error("nf"); }; }
export function mk2(n: i64): i64 { const f = make2(); if (n > 1) { f(); } return n; }
export function some(n: i64): boolean { return [1, 2, 3].some((x) => { if (x === n) throw new Error("some"); return x > 5; }); }
function n0(): void {}
export function inTry(n: i64): i64 {
  return [n, 1].map((x) => { try { if (x > 1) throw new Error("i"); return x; } catch { return 0; } finally { n0(); } }).reduce((a, b) => a + b, n);
}
