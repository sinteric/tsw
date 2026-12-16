type Todo = { id: i64; title: string; done: boolean; hours: i64 };

const FIXED: i64[] = [5, 3, 9, 1, 3];

function size(n: i64): i64 {
  return n < 0 ? 0 : n > 64 ? 64 : n;
}

function noise(n: i64): i64[] {
  const xs: i64[] = [];
  let s = n * 7 + 3;
  for (let i = 0; i < size(n); i++) {
    s = (s * 1103515245 + 12345) % 2147483648;
    xs.push((s % 41) - 20);
  }
  return xs;
}

function todos(n: i64): Todo[] {
  const out: Todo[] = [];
  for (const h of noise(n)) {
    const id = out.length;
    out.push({ id: id, title: `task ${id}`, done: h % 3 === 0, hours: h % 5 });
  }
  return out;
}

function byHours(a: Todo, b: Todo): i64 {
  return a.hours - b.hours;
}

function digest(xs: readonly i64[]): i64 {
  return xs.reduce((h, x, i) => (h * 31 + x + i) % 1000000007, 17);
}

export function ascending(n: i64): i64 {
  const xs = noise(n);
  xs.sort((a, b) => a - b);
  return digest(xs);
}

export function descending(n: i64): i64 {
  const xs = noise(n);
  xs.sort((a, b) => {
    if (a < b) {
      return 1;
    }
    return a > b ? -1 : 0;
  });
  return digest(xs);
}

export function stableByHours(n: i64): i64 {
  const ts = todos(n);
  ts.sort(byHours);
  return digest(ts.map(t => t.id));
}

export function stableTwoKeys(n: i64): i64 {
  const ts = todos(n);
  ts.sort((a, b) => (a.done === b.done ? 0 : a.done ? 1 : -1));
  return digest(ts.map(t => t.id * 10 + t.hours));
}

export function returnsSame(n: i64): i64 {
  const xs = noise(n);
  const ys = xs.sort((a, b) => b - a);
  ys.push(1000);
  return xs.length * 1000 + digest(xs);
}

export function copySorted(n: i64): i64 {
  const xs = noise(n);
  const ys = xs.toSorted((a, b) => a - b);
  ys.push(5);
  return digest(xs) * 3 + digest(ys);
}

export function sortConstant(n: i64): i64 {
  const ys = FIXED.toSorted((a, b) => a - b);
  ys.push(n);
  return digest(ys) + digest(FIXED);
}

export function floats(n: i64): f64 {
  const xs: f64[] = [];
  for (const x of noise(n)) {
    xs.push(toF64(x) / 4.0);
  }
  xs.sort((a, b) => a - b);
  return xs.reduce((s, x) => s * 1.5 + x, 0.0);
}

export function nanCompare(n: i64): i64 {
  const xs = noise(n);
  xs.sort((a, b) => (a === b ? 0.0 / 0.0 : toF64(a - b)));
  return digest(xs);
}

export function rows(n: i64): i64 {
  const grid: i64[][] = [];
  for (const x of noise(n)) {
    grid.push([x % 4, x]);
  }
  grid.sort((a, b) => (a[0] ?? 0) - (b[0] ?? 0));
  return digest(grid.map(r => r[1] ?? 0));
}

export function titles(n: i64): string {
  const ts = todos(n);
  ts.sort((a, b) => b.hours - a.hours);
  return ts.map(t => t.title).reduce((a, b) => a + "," + b, "");
}

export function tiny(n: i64): i64 {
  const one: i64[] = [n];
  one.sort((a, b) => a - b);
  const none: i64[] = [];
  none.sort((a, b) => a - b);
  return (one[0] ?? 0) + none.length;
}
