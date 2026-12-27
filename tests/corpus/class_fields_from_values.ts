declare function askLater(k: i64): Promise<i64>;

class Point {
  x = 1;
  y = 2;
}

class Till {
  total = 0;
  count = 0;
  name = "till";
  open = false;
  rate = 1.5;
  at = new Point();
  log = ["start"];
  seen = new Set([1, 2]);
  by = new Map<string, i64>();
  best = pick(3);
  pair = { low: 0, high: 10 };
  next = this.count + 5;
  readonly kind = "till";
  readonly step = 2;
  readonly on = true;

  add(price: number): number {
    this.total += price;
    this.count += this.step;
    this.log.push(`${this.count}`);
    this.by.set(`k${this.count}`, this.count);
    this.open = !this.open;
    this.pair.low -= 1;
    this.at.x += this.pair.low;
    return this.total * this.rate;
  }

  left(): i64 {
    let left = this.step;
    left -= 5;
    return left;
  }

  text(): string {
    const { total, name, at, best } = this;
    return `${name} ${total} ${at.x} ${best ?? -1} ${this.next} ${this.log.join(",")} ${this.seen.size} ${this.by.size} ${this.open} ${this.pair.low}`;
  }
}

function pick(n: i64) {
  return n > 2 ? n * 2 : null;
}

export function till(n: i64, price: number): string {
  const t = new Till();
  let last = 0.25;
  for (let i = 0; i < n % 5; i++) last = t.add(price + i);
  return `${last} ${t.text()} ${t.left()}`;
}

export function kinds(): string {
  const t = new Till();
  const kind: "till" = t.kind;
  const on: true = t.on;
  let step = t.step;
  step += 3;
  return `${kind} ${on} ${step}`;
}

class Shelf<T> {
  items: T[] = [];
  used = 0;
  weight = 0;

  put(x: T, weight: number): Shelf<T> {
    this.items.push(x);
    this.used += 1;
    this.weight += weight;
    return this;
  }
}

export function shelves(n: i64): string {
  const a = new Shelf<string>().put("a", 0.5).put("b", n);
  const b = new Shelf<Point>().put(new Point(), 1);
  b.items[0]!.x += n % 100;
  return `${a.items.join("+")} ${a.used} ${a.weight} ${b.weight} ${b.items[0]!.x}`;
}

function made() {
  return new Later().second;
}

class First {
  value = made();
  other = 7;
}

class Later {
  second = "from later";
  third = new Inner().deep;
}

class Inner {
  deep = [[1, 2], [3]];
}

export function order(): string {
  const l = new Later();
  l.third.push([4]);
  return `${new First().value} ${l.third.length} ${new First().other}`;
}

class Node2 {
  next: Node2 | null = null;
  depth = 0;
}

export function chain(n: i64): i64 {
  let head = new Node2();
  for (let i = 0; i < n % 7; i++) {
    const node = new Node2();
    node.next = head;
    node.depth = head.depth + 1;
    head = node;
  }
  return head.depth;
}

class Refused extends Error {
  code = 400;
  readonly part = "head";
}

class Missing extends Refused {
  code = 404;
  hint = this.part + "?";
}

export function refused(b: boolean): string {
  try {
    if (b) throw new Refused("no");
    throw new Missing("gone");
  } catch (e) {
    if (e instanceof Missing) return `${e.code} ${e.hint} ${e.part}`;
    if (e instanceof Refused) return `${e.code} ${e.message}`;
    return "";
  }
}

export async function waited(n: i64): Promise<string> {
  const t = new Till();
  t.count = await askLater(n);
  t.total += 0.5;
  const got = await askLater(t.count);
  return `${t.text()} ${got}`;
}
