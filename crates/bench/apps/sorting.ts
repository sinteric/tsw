type Todo = { id: i64; title: string; done: boolean; hours: i64 };

function rows(n: i64): Todo[] {
  const out: Todo[] = [];
  let s: i64 = 12345;
  for (let i = 0; i < n; i++) {
    s = (s * 1103515245 + 12345) % 2147483648;
    out.push({ id: i, title: `task ${i}`, done: s % 3 === 0, hours: s % 100 });
  }
  return out;
}

function digest(ts: readonly Todo[]): i64 {
  return ts.reduce((h, t, i) => (h * 31 + t.id + i) % 1000000007, 17);
}

export function unsorted(n: i64): i64 {
  return digest(rows(n));
}

export function builtin(n: i64): i64 {
  const ts = rows(n);
  ts.sort((a, b) => a.hours - b.hours);
  return digest(ts);
}

export function byHand(n: i64): i64 {
  let src = rows(n);
  let dst = [...src];
  for (let width = 1; width < n; width = width * 2) {
    for (let lo = 0; lo < n; lo = lo + width * 2) {
      const mid = lo + width < n ? lo + width : n;
      const hi = mid + width < n ? mid + width : n;
      let a = lo;
      let b = mid;
      for (let k = lo; k < hi; k++) {
        const x = a < mid ? src[a] : null;
        const y = b < hi ? src[b] : null;
        if (x !== null && (y === null || x.hours <= y.hours)) {
          dst[k] = x;
          a++;
        } else if (y !== null) {
          dst[k] = y;
          b++;
        }
      }
    }
    const t = src;
    src = dst;
    dst = t;
  }
  return digest(src);
}
