async function step(k: i64): Promise<i64> {
  const v = await loadNum(k);
  if (k > 2) throw new Error(`step ${k}`);
  return v;
}
declare function loadNum(k: i64): Promise<i64>;
export async function f(n: i64): Promise<i64> {
  try { return await step(n); } catch (e) { return -1; }
}
export async function g(n: i64): Promise<string> {
  let s = "";
  try {
    const a = await loadNum(1);
    s += `${a}`;
    await step(n);
    s += "after";
  } catch (e) {
    const b = await loadNum(2);
    s += `caught ${e} ${b}`;
  } finally {
    const c = await loadNum(3);
    s += `fin ${c}`;
  }
  return s;
}
export async function un(n: i64): Promise<i64> { return await step(n); }
export async function now(n: i64): Promise<i64> { if (n > 2) throw new Error("now"); return n; }
export async function loop(n: i64): Promise<string> {
  let s = "";
  for (let i = 0; i < 5; i++) {
    try {
      if (i === n) continue;
      const v = await step(i);
      s += `${v} `;
    } catch (e) { s += `${e} `; break; } finally { const w = await loadNum(i); s += w > 3 ? "x" : "y"; }
  }
  return s;
}
export async function ret(n: i64): Promise<i64> {
  try { return await step(n); } finally { await loadNum(1); }
}
export async function die(n: i64): Promise<i64> {
  const v = await loadNum(n);
  try { throw new Error(`d${v}`); } finally { await loadNum(1); if (n > 5) throw new Error("last"); }
}
async function nope(m: string): Promise<never> { await loadNum(1); throw new Error(m); }
export async function nv(n: i64): Promise<i64> {
  if (n > 1) { await nope("never"); }
  return n;
}
const arrow = async (n: i64): Promise<i64> => { if (n > 1) throw new Error("arrow"); const v = await loadNum(n); return v; };
export async function ar(n: i64): Promise<string> { try { const v = await arrow(n); return `${v}`; } catch (e) { return `${e}`; } }
