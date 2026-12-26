function* count(n: i64): Generator<i64> {
  for (let i = 0; i < n; i++) {
    yield i;
  }
}
export function sum(n: i64): i64 {
  let s = 0;
  for (const x of count(n % 10)) {
    s += x;
  }
  return s;
}
function* fib() {
  let a = 0;
  let b = 1;
  while (true) {
    yield a;
    const next = a + b;
    a = b;
    b = next;
  }
}
export function firstFib(n: i64): string {
  const out: i64[] = [];
  for (const x of fib()) {
    if (x > 500 || out.length > n) {
      break;
    }
    out.push(x);
  }
  return out.join(",");
}
const log: string[] = [];
function* guarded(said: string[]): Generator<string | null> {
  try {
    yield "a";
    yield null;
    yield "b";
  } finally {
    said.push("closed");
  }
}
export function closes(n: i64): string {
  const said: string[] = [];
  let k = 0;
  for (const x of guarded(said)) {
    said.push(x ?? "none");
    k += 1;
    if (k === n) {
      break;
    }
  }
  return said.join(" ");
}
export function thrown(n: i64): string {
  const said: string[] = [];
  try {
    for (const x of guarded(said)) {
      if (n > 0) {
        throw new Error("stop");
      }
      said.push(x ?? "none");
    }
  } catch (e) {
    if (e instanceof Error) {
      said.push(e.message);
    }
  }
  return said.join(" ");
}
class Tree {
  left: Tree | null = null;
  right: Tree | null = null;
  constructor(readonly_: i64) {
    this.v = readonly_;
  }
  v: i64;
  *walk(): Generator<i64> {
    if (this.left) {
      yield* this.left.walk();
    }
    yield this.v;
    if (this.right) {
      yield* this.right.walk();
    }
  }
}
export function tree(a: i64): string {
  const t = new Tree(a);
  t.left = new Tree(a % 7);
  t.right = new Tree(a % 5);
  t.left.left = new Tree(3);
  return [...t.walk()].join(",") + Array.from(t.walk(), (x) => x % 3).join("");
}
export function hand(n: i64): string {
  const g = count(3);
  const a = g.next();
  const b = g.next();
  const c = g.next();
  const d = g.next();
  const e = g.next();
  return `${a.done ? -1 : a.value} ${b.done ? -1 : b.value} ${c.done ? -1 : c.value} ${d.done ? -1 : d.value} ${e.done ? -1 : e.value} ${n}`;
}
export function nested(n: i64): i64 {
  let total = 0;
  function* up(k: i64): Generator<i64> {
    total += 100;
    yield k + (n % 3);
    total += 1000;
    yield* [1, 2, 3];
  }
  for (const x of up(5)) {
    total += x;
  }
  return total;
}
export function big(n: i64): i64 {
  return new Set(count(n % 100)).size;
}
function* letters() {
  yield* "héy";
  yield "!";
}
export function text(n: i64): string {
  return [...letters(), n > 0 ? "x" : "y"].join("-");
}
