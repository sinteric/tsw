type Task = { title: string; done: boolean; hours: number; prio: i64 };

function tasks(h: number, p: i64): Task[] {
  return [
    { title: "plan", done: true, hours: h, prio: p },
    { title: "build", done: false, hours: 2.5, prio: 3 },
    { title: "test", done: false, hours: h / 2, prio: p - 1 },
    { title: "ship", done: true, hours: 0.5, prio: 5 },
  ];
}

export function openCount(h: number, p: i64): i64 {
  return tasks(h, p).filter(t => !t.done).length;
}

export function openHours(h: number, p: i64): number {
  return tasks(h, p)
    .filter(t => !t.done)
    .map(t => t.hours)
    .reduce((sum, x) => sum + x, 0);
}

export function maxPrio(h: number, p: i64): i64 {
  return tasks(h, p).reduce((m, t) => (t.prio > m ? t.prio : m), -1000);
}

export function urgentTitles(h: number, p: i64): string {
  const ts = tasks(h, p).filter(t => t.prio >= p).map(t => t.title);
  let out = "";
  ts.forEach(s => {
    out = `${out}${s};`;
  });
  return out;
}

export function anyLong(h: number, limit: number): boolean {
  return tasks(h, 1).some(t => t.hours > limit);
}

export function allShort(h: number, limit: number): boolean {
  return tasks(h, 1).every(t => t.hours <= limit);
}

export function firstOpen(h: number, p: i64): string {
  const t = tasks(h, p).find(t => !t.done && t.prio > p);
  if (t === null) {
    return "none";
  }
  return t.title;
}

export function indexOf(p: i64, want: i64): i64 {
  return tasks(1, p).findIndex(t => t.prio === want);
}

export function scaled(k: i64, n: i64): i64 {
  const xs: i64[] = [n, n + 1, n + 2, n * 3];
  const ys = xs.map(x => x * k);
  let s = 0;
  for (let i = 0; i < ys.length; i++) {
    s += ys[i] ?? 0;
  }
  return s;
}

export function blockBody(n: i64): i64 {
  const xs: i64[] = [n, -n, n * 2, 7, -3];
  const ys = xs.map(x => {
    if (x < 0) {
      return -x;
    }
    let y = x;
    for (let i = 0; i < 3; i++) {
      if (y > 20) {
        break;
      }
      y = y * 2;
    }
    return y;
  });
  return ys.reduce((a, b) => a + b, 0);
}

export function localFn(a: i64, b: i64): i64 {
  const twice = (x: i64): i64 => x * 2;
  const clampTo = (x: i64, hi: i64): i64 => {
    if (x > hi) {
      return hi;
    }
    return x;
  };
  return clampTo(twice(a) + twice(b), 100);
}

export function capture(base: i64, n: i64): i64 {
  const k = base + 1;
  const add = (x: i64): i64 => x + k;
  {
    const k = 1000;
    return add(n) + k;
  }
}

export function counter(n: i64): i64 {
  let count = 0;
  const xs: i64[] = [n, n + 1, n + 2, n + 3];
  xs.forEach(x => {
    if (x % 2 === 0) {
      count += 1;
    }
  });
  const bump = (by: i64): void => {
    count += by;
  };
  bump(10);
  bump(n);
  return count;
}

export function passLocal(n: i64): i64 {
  const even = (x: i64): boolean => x % 2 === 0;
  const xs: i64[] = [n, n + 1, n + 2, n + 3, n + 5];
  return xs.filter(even).length;
}

export function nested(n: i64): i64 {
  const rows: i64[][] = [[n, 1], [2, n], [n, n]];
  return rows
    .map(r => r.reduce((s, x) => s + x * n, 0))
    .filter(v => v > 3)
    .length;
}

export function withIndex(n: i64): i64 {
  const xs: i64[] = [n, n, n, n];
  return xs.map((x, i) => x * i).reduce((s, x) => s + x, 0);
}

export function pushWhile(n: i64): i64 {
  const xs: i64[] = [n, n + 1];
  xs.forEach(x => {
    xs.push(x * 10);
  });
  return xs.length * 1000 + xs.reduce((s, x) => s + x, 0);
}

export function nothing(n: i64): i64 {
  const xs: i64[] = [];
  const m = xs.map(x => x + n).length;
  const f = xs.find(x => x > n);
  const g = xs.some(x => x > n);
  const h = xs.every(x => x > n);
  return m + (f ?? 7) + (g ? 10 : 0) + (h ? 100 : 0) + xs.findIndex(x => x === n);
}

export function overflowInside(n: i64): i64 {
  const xs: i64[] = [n, n];
  return xs.map(x => x * 4611686018427387904).length;
}

declare function getNum(k: i64): i64;
declare function loadNum(k: i64): Promise<i64>;

class Cart {
  lines: i64[];
  bonus: i64;
  constructor(bonus: i64) {
    this.lines = [];
    this.bonus = bonus;
  }
  add(n: i64): void {
    this.lines.push(n);
  }
  total(): i64 {
    return this.lines.map(x => x + this.bonus).reduce((s, x) => s + x, 0);
  }
  biggest(): i64 {
    const f = this.lines.find(x => x > this.bonus * 2);
    return f ?? -1;
  }
}

export function cart(a: i64, b: i64): i64 {
  const c = new Cart(b);
  c.add(a);
  c.add(a * 2);
  c.add(3);
  return c.total() * 100 + c.biggest();
}

export async function awaited(n: i64): Promise<i64> {
  const xs: i64[] = [n, n + 1, n + 2];
  const before = xs.filter(x => x % 2 === 0).length;
  const v = await loadNum(n);
  const after = xs.map(x => x + v).reduce((s, x) => s + x, before);
  const w = await loadNum(after);
  return xs.some(x => x === w) ? after : after + w;
}

export function hostInside(n: i64): i64 {
  const xs: i64[] = [n, n + 1, n + 2];
  return xs.map(x => getNum(x)).reduce((s, x) => s + x, 0);
}

export function chained(n: i64): i64 {
  const inc = (x: i64): i64 => x + 1;
  const twiceInc = (x: i64): i64 => inc(inc(x));
  const xs: i64[] = [n, n * 2];
  return xs.map(twiceInc).map(x => inc(x) * 10).reduce((s, x) => s + x, 0);
}

export function joined(n: i64): string {
  const xs: i64[] = [n, n + 1, n + 2];
  return xs.reduce((s, x) => `${s}[${x}]`, "");
}

export function floats(p: number): number {
  const ps: number[] = [p, p * 2, 0.5];
  return ps.map(x => x / 3).reduce((s, x) => s + x, 0);
}

export function staged(n: i64): i64 {
  let best = 0;
  stage: {
    const xs: i64[] = [n, n + 4, n + 2];
    best = xs.reduce((m, x) => (x > m ? x : m), n);
  }
  return best;
}

export function earlyOut(n: i64): i64 {
  const xs: i64[] = [1, 2, 3, n, 5];
  let seen = 0;
  const pos = xs.findIndex(x => {
    seen += 1;
    return x > 4;
  });
  return pos * 100 + seen;
}

export function voidReturn(n: i64): i64 {
  let s = 0;
  const xs: i64[] = [n, -n, n * 3];
  xs.forEach(x => {
    if (x < 0) {
      return;
    }
    s += x;
  });
  return s;
}
