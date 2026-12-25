type Size = "small" | "large";
type Part = { name: string; size?: Size; price?: decimal; tags?: string[]; at?: { x: f64; y?: f64 }; on?: boolean };
type Line = { kind: "part"; part?: Part; count?: i32 } | { kind: "note"; text?: string };
const PLAIN = { name: "plain", size: "small" } as const;
function priced(): Part {
  return { name: "priced", price: decimal("2.50"), at: { x: 1 } };
}
function part(n: i64): Part {
  switch (n % 5) {
    case 0:
      return priced();
    case 1:
      return { ...PLAIN };
    case 2:
      return { ...priced(), size: "large", tags: ["a", "b"], on: n > 2 };
    case 3:
      return { name: "at", at: { x: 2, y: 0.5 }, tags: [], on: true };
    default:
      return { ...priced(), ...PLAIN };
  }
}
function shown(p: Readonly<Part>): string {
  const { name, size = "small", tags = ["none"], at } = p;
  const { x, y = -2 } = at ?? { x: 9 };
  return `${name} ${size} ${p.price?.toString() ?? "free"} ${tags.join("+")} ${x} ${y} ${p.on ? "on" : "off"}`;
}
export function parts(n: i64): string {
  return shown(part(n));
}
export function first(n: i64): string {
  const p = part(n);
  return `${p.tags?.[0]?.toUpperCase() ?? "-"} ${p.tags?.length ?? -1} ${p.at?.y?.toFixed(1) ?? "?"}`;
}
export function sized(n: i64): i64 {
  switch (part(n).size) {
    case "small":
      return 1;
    case "large":
      return 2;
    default:
      return 3;
  }
}
function line(n: i64): Line {
  if (n % 3 === 0) {
    return { kind: "note" };
  }
  return n % 3 === 1 ? { kind: "part", part: part(n), count: 3 } : { kind: "part" };
}
export function lines(n: i64): string {
  const l = line(n);
  if (l.kind === "note") {
    return l.text ?? "no text";
  }
  return `${l.part?.name ?? "no part"} ${l.count ?? 0}`;
}
export function changed(n: i64): string {
  const p = { ...part(n) };
  p.size ??= "large";
  p.on = !p.on;
  if (p.at) {
    p.at = { ...p.at, y: (p.at.y ?? 0) + 1 };
  }
  p.tags?.push("new");
  return shown(p) + shown(part(n));
}
export function counted(n: i64): i64 {
  const all: Part[] = [];
  for (let i = 0; i < n; i++) {
    all.push(part(i));
  }
  const on = all.filter((p) => p.on).length;
  const big = all.filter((p) => p.size === "large").length;
  const found = all.find((p) => p.tags != null && p.tags.length > 0);
  return on * 100 + big * 10 + (found?.tags?.length ?? 0);
}
class Tree {
  readonly n: i64;
  left?: Tree;
  right?: Tree;
  constructor(n: i64) {
    this.n = n;
  }
  add(n: i64): void {
    if (n < this.n) {
      if (this.left) {
        this.left.add(n);
      } else {
        this.left = new Tree(n);
      }
      return;
    }
    if (this.right == null) {
      this.right = new Tree(n);
    } else {
      this.right.add(n);
    }
  }
  sum(): i64 {
    return this.n + (this.left?.sum() ?? 0) + (this.right?.sum() ?? 0);
  }
  least(): i64 {
    let t: Tree = this;
    while (t.left) {
      t = t.left;
    }
    return t.n;
  }
}
export function tree(n: i64): i64 {
  const t = new Tree(n);
  for (const k of [5, 1, 9, 3, 7]) {
    t.add(k);
  }
  return t.sum() * 100 + t.least() * 10 + (t.left?.right?.n ?? 0);
}
type Page<T, M> = { items: T[]; more?: M };
function page<T, M>(items: T[], more?: M): Page<T, M> {
  return more == null ? { items } : { items, more };
}
export function pages(n: i64): string {
  const a = page<i64, string>([n]);
  const b = page([n, 2], `m${n}`);
  const c = page(["x"], { at: n });
  return `${a.more ?? "end"} ${b.more ?? "end"} ${c.more?.at ?? -1} ${a.items.length + b.items.length}`;
}
function counts(b: boolean): { a?: i64; b: number } {
  return b ? { a: 1, b: 2 } : { b: 3 };
}
export function mixed(n: i64): number {
  let total = 0;
  const c = counts(n > 1);
  total += c.a ?? 0.5;
  return total + c.b;
}

type Limits = { most?: i64; least?: i64; name?: string };

export function firstThere(a: i64, b: i64): i64 {
  const l: Limits = {};
  if (a > 0) {
    l.most = a;
  }
  if (b > 0) {
    l.least = b;
  }
  return l.most ?? l.least ?? -1;
}

function either(a?: string[], b?: string[], c: string[] | null = null): string[] {
  return a ?? b ?? c ?? ["none"];
}

export function firstList(n: i64): string {
  const a = n === 1 ? either(["a"]) : either();
  return `${a.join(",")} ${either([], ["b"]).length} ${either(["x"], ["y"], ["z"])[0] ?? "-"}`;
}

export function firstHalf(a: i64): f64 {
  const l: Limits = a > 0 ? { least: a } : {};
  return l.most ?? l.least ?? 0.5;
}
