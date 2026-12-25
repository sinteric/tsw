export function f(n: i64): string {
  let log = "";
  for (let i = 0; i < n; i++) {
    try {
      if (i === 1) continue;
      if (i === 4) break;
      if (i === 3) throw new Error("three");
      log += `b${i}`;
    } catch (e) {
      log += `c${e}`;
    } finally {
      log += "f";
    }
  }
  return log;
}
export function g(n: i64): i64 {
  let k: i64 = 0;
  try {
    k = 1;
    if (n > 1) return k + 10;
    k = 2;
  } finally {
    k = k + 100;
  }
  return k;
}
export function over(n: i64): i64 {
  try {
    if (n > 1) throw new Error("lost");
    return 1;
  } finally {
    if (n > 3) return 9;
  }
}
export function swallow(n: i64): i64 {
  while (true) {
    try { throw new Error("x"); } finally { break; }
  }
  return n;
}
export function nested(n: i64): string {
  let s = "";
  try {
    try {
      try { if (n > 0) throw new Error("a"); s += "0"; } finally { s += "1"; }
      s += "2";
    } catch (e) { s += "3"; if (n > 1) throw new Error("b"); } finally { s += "4"; }
    s += "5";
  } catch (e) { s += `6${e}`; }
  return s;
}
