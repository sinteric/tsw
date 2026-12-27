declare function askLater(k: i64): Promise<i64>;

type Spot = { x: i64; y: i64 };

function clamp(n: i64, low = 0, high = 100): i64 {
  if (n < low) n = low;
  if (n > high) n = high;
  low += 1;
  return n * 1000 + low;
}

export function clamps(n: i64): i64 {
  return clamp(n) + clamp(n, 5) + clamp(n, -5, 5);
}

function pad(text: string, width?: i64, fill: string | null = null): string {
  width ??= 6;
  fill ??= ".";
  while (text.length < width) text = fill + text;
  return text;
}

export function pads(s: string): string {
  return `${pad(s)} ${pad(s, 8)} ${pad(s, 9, "-")}`;
}

function shift({ x, y }: Spot, [a, b]: [i64, string], ...rest: i64[]): string {
  x += y;
  a *= 2;
  b += "!";
  rest = rest.concat([x]);
  rest.push(a);
  return `${x} ${y} ${a} ${b} ${rest.join(",")}`;
}

export function shifts(n: i64): string {
  const at = { x: n % 100, y: 2 };
  const text = shift(at, [3, "b"], 7, 8);
  return `${text} ${at.x}`;
}

export function callbacks(n: i64): string {
  const xs = [1, 2, 3, n % 100];
  let seen = 0;
  xs.forEach((x, i) => {
    x += i;
    i = 0;
    seen += x + i;
  });
  const doubled = xs.map((x) => {
    x *= 2;
    return x;
  });
  const sum = xs.reduce((all, x) => {
    all += x;
    x = 0;
    return all + x;
  }, 0);
  const texts = ["a", "b"].map((s, i) => {
    for (; i >= 0; i--) s += "x";
    return s;
  });
  return `${xs.join(",")} ${seen} ${doubled.join(",")} ${sum} ${texts.join(",")}`;
}

export function shared(n: i64): i64 {
  return counted(n % 100);
}

function counted(n: i64): i64 {
  const add = (by: i64) => {
    n += by;
    by = 0;
    return by;
  };
  add(3);
  n += add(4);
  return n;
}

function half(text: string | i64): i64 {
  if (typeof text === "string") text = text.length;
  text -= 1;
  return text;
}

export function halves(s: string, n: i64): i64 {
  return half(s) + half(n % 100);
}

function* down(from: i64, step = 1): Generator<i64> {
  while (from > 0) {
    yield from;
    from -= step;
    step += 1;
  }
}

export function steps(): string {
  return [...down(9), ...down(4, 2)].join(",");
}

export async function waits(n: i64, tries = 2): Promise<i64> {
  let all = 0;
  while (tries > 0) {
    tries -= 1;
    n = (n % 1000) + (await askLater(n));
    all += n;
  }
  return all;
}

class Gauge {
  held = 0;

  set level(to: i64) {
    if (to > 10) to = 10;
    this.held = to;
  }

  most(other: Gauge): Gauge {
    if (other.held < this.held) other = this;
    return other;
  }
}

export function gauges(n: i64): i64 {
  const a = new Gauge();
  const b = new Gauge();
  a.level = n;
  b.level = 4;
  a.most(b).held += 1;
  return a.held * 100 + b.held;
}

function swap<T>(a: T, b: T): T[] {
  const old = a;
  a = b;
  b = old;
  return [a, b];
}

export function swaps(n: i64): string {
  return `${swap(n, 1).join(" ")} ${swap("p", "q").join(" ")}`;
}

function walk(head: Link | null): i64 {
  let all = 0;
  while (head !== null) {
    all += head.value;
    head = head.next;
  }
  return all;
}

type Link = { value: i64; next: Link | null };

export function walks(): i64 {
  const list: Link = { value: 1, next: { value: 2, next: { value: 3, next: null } } };
  return walk(list) * 10 + list.value;
}
