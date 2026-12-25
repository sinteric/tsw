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
    if (n > 3) throw new Error("last");
  }
}
export function loops(n: i64): i64 {
  let k = 0;
  while (k < 9) {
    try {
      if (k > n) { break; }
      k += 1;
    } finally {
      for (const x of [1, 2, 3]) {
        if (x === n) { continue; }
        if (x > n + 1) { break; }
        k += x;
      }
      switch (n) {
        case 1:
          k += [k].map((x) => { return x + 1; }).length;
          break;
      }
    }
  }
  return k;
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
