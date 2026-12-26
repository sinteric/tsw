function* loud(said: string[], n: i64): Generator<i64> {
  try {
    for (let i = 0; i < n; i++) {
      said.push(`y${i}`);
      yield i;
    }
  } finally {
    said.push("end");
  }
}
export function from(n: i64): string {
  const said: string[] = [];
  const xs = Array.from(loud(said, 3), (x) => {
    said.push(`f${x}`);
    return x * 2;
  });
  return `${said.join(" ")} | ${xs.join()} ${n}`;
}
export function fromThrows(n: i64): string {
  const said: string[] = [];
  try {
    Array.from(loud(said, 3), (x) => {
      said.push(`f${x}`);
      if (x === n % 3) {
        throw new Error("no");
      }
      return x * 2;
    });
  } catch (e) {
    said.push(e instanceof Error ? e.message : "");
  }
  return said.join(" ");
}
export function groups(n: i64): string {
  const said: string[] = [];
  const m = Map.groupBy([...loud(said, 4)], (x) => {
    said.push(`g${x}`);
    return x % 2;
  });
  return `${said.join(" ")} ${m.size} ${n}`;
}
export function maxes(n: i64): i64 {
  return Math.max(0, ...loud([], 5)) + n;
}
function* both(n: i64): Generator<[string, i64]> {
  yield ["a", n];
  yield ["b", 2];
}
export function made(n: i64): string {
  const m = new Map(both(n));
  const o = Object.fromEntries(both(n));
  return `${m.size} ${m.get("a") ?? 0} ${Object.keys(o).join()}`;
}
export function sets(n: i64): string {
  const said: string[] = [];
  const s = new Set(loud(said, 3));
  const u = s.union(new Set(loud(said, 5)));
  return `${s.size} ${u.size} ${said.join(" ")} ${n}`;
}
export function lists(n: i64): string {
  const xs: i64[] = [9];
  xs.push(...loud([], 3));
  return [n, ...xs, ...loud([], 2)].join();
}
export function twice(n: i64): string {
  const g = loud([], 5);
  const a: i64[] = [];
  for (const x of g) {
    a.push(x);
    if (x === 2) {
      break;
    }
  }
  return `${a.join()} ${[...g].length} ${n}`;
}
export function rest(n: i64): string {
  const said: string[] = [];
  const g = loud(said, 5);
  g.next();
  const [a, b] = [...g];
  return `${a ?? -1} ${b ?? -1} ${said.join(" ")} ${n}`;
}
export function each(n: i64): string {
  const said: string[] = [];
  for (const [i, x] of [...loud(said, 3)].entries()) {
    said.push(`${i}:${x}`);
  }
  return `${said.join(" ")} ${n}`;
}
class Tree {
  left: Tree | null = null;
  right: Tree | null = null;
  value: i64;
  constructor(v: i64) {
    this.value = v;
  }
  add(v: i64): void {
    if (v < this.value) {
      if (this.left === null) {
        this.left = new Tree(v);
      } else {
        this.left.add(v);
      }
    } else {
      if (this.right === null) {
        this.right = new Tree(v);
      } else {
        this.right.add(v);
      }
    }
  }
  *walk(): Generator<i64> {
    if (this.left) {
      yield* this.left.walk();
    }
    yield this.value;
    if (this.right) {
      yield* this.right.walk();
    }
  }
}
export function tree(n: i64): string {
  const t = new Tree(5);
  for (const v of [3, 8, 1, 4, 9, n]) {
    t.add(v);
  }
  return [...t.walk()].join();
}
function* over(xs: i64[]): Generator<i64> {
  for (const x of xs) {
    yield x;
  }
}
export function grown(n: i64): string {
  const xs = [1, 2, n];
  const out: i64[] = [];
  for (const x of over(xs)) {
    out.push(x);
    if (xs.length < 6) {
      xs.push(x + 10);
    }
  }
  return out.join();
}
export function inner(n: i64): string {
  function* down(k: i64): Generator<i64> {
    if (k > 0) {
      yield k;
      yield* down(k - 1);
    }
  }
  const add = (by: i64) => {
    let t = 0;
    for (const x of down(4)) {
      t += x + by;
    }
    return t;
  };
  return `${add(1)} ${add(n)}`;
}
function* words(s: string): Generator<string> {
  let word = "";
  for (const c of s) {
    if (c === " ") {
      if (word !== "") {
        yield word;
      }
      word = "";
      continue;
    }
    word += c;
  }
  if (word !== "") {
    yield word;
  }
}
export function texts(n: i64): string {
  return [...words(`the  quick ${n} 갈색 fox `)].join("|");
}
type Tok = { kind: "num"; at: f64 } | { kind: "op"; text: string };
function* toks(s: string): Generator<Tok> {
  for (const w of words(s)) {
    switch (w) {
      case "+":
      case "*":
        yield { kind: "op", text: w };
        break;
      default:
        yield { kind: "num", at: parseF64(w) ?? 0 };
    }
  }
}
export function lexed(n: i64): string {
  let out = "";
  for (const t of toks(`1.5 + ${n} * 2`)) {
    out += t.kind === "num" ? `<${t.at}>` : t.text;
  }
  return out;
}
