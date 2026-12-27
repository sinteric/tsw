declare class Cell<T> {
  get(): T;
  set(v: T): void;
}
declare function cell<T>(v: T): Cell<T>;

type Node = { id: i64; name: string; kids: Node[] };
type Shape =
  | { kind: "leaf"; n: i64 }
  | { kind: "pair"; left: Shape; right: Shape }
  | { kind: "many"; all: Map<string, Shape>; note?: string };
type Link = { value: number; next: Link | null };
type Block = string | i64 | Section | Block2[];
type Block2 = { words: string; under: Section | null };
type Section = { title: string; blocks: Block[] };
type Tree<T> = { value: T; kids: Tree<T>[] };
type Folder = { files: Record<string, i64>; folders: Record<string, Folder>; parent: [Folder, i64] | null };

function count(n: Node): i64 {
  return n.kids.reduce((sum, k) => sum + count(k), 1);
}

function outline(n: Node, depth: i64): string {
  return "\n" + " ".repeat(depth) + n.name + n.kids.map((k) => outline(k, depth + 1)).join("");
}

function build(depth: i64, id: i64): Node {
  const kids: Node[] = [];
  for (let i = 0; i < depth; i++) kids.push(build(depth - 1, id * 10 + i));
  return { id, name: `n${id}`, kids };
}

export function nodes(n: i64): string {
  const top = build(n % 5, 1);
  const c = cell(top);
  top.name = "changed";
  top.kids.push({ id: 0, name: "late", kids: [] });
  const got = c.get();
  got.kids.push({ id: 99, name: "extra", kids: [] });
  return `${count(got)} ${count(c.get())} ${outline(got, 0)}`;
}

export function lists(n: i64): string {
  const got = cell([build(1, n), build(2, 7)]).get();
  const maybe = cell<Node | null>(n % 2 === 0 ? got[0]! : null).get();
  return `${got.map(count).join()} ${maybe?.kids[0]?.name ?? "none"}`;
}

function sum(s: Shape): i64 {
  switch (s.kind) {
    case "leaf":
      return s.n;
    case "pair":
      return sum(s.left) * 2 + sum(s.right);
    case "many": {
      let all = s.note?.length ?? 0;
      for (const [k, v] of s.all) all += k.length * sum(v);
      return all;
    }
  }
}

export function shapes(n: i64): string {
  const leaf: Shape = { kind: "leaf", n };
  const pair: Shape = { kind: "pair", left: leaf, right: { kind: "leaf", n: 3 } };
  const many: Shape = { kind: "many", all: new Map<string, Shape>([["a", pair], ["bcd", leaf]]) };
  const noted: Shape = { kind: "many", all: new Map<string, Shape>([["x", many]]), note: `n${n}` };
  const all: Shape[] = [leaf, pair, many, noted];
  return all.map((s) => `${sum(cell(s).get())}`).join();
}

export function chain(n: i64): number {
  let at: Link | null = null;
  for (let i = 0; i < n % 100; i++) at = { value: i / 2, next: at };
  let total = 0.0;
  for (let l = cell(at).get(); l !== null; l = l.next) total = total * 0.5 + l.value;
  return total;
}

function words(b: Block): string {
  if (typeof b === "string") return b;
  if (Array.isArray(b)) return b.map((x) => x.words + (x.under === null ? "" : section(x.under))).join("+");
  return typeof b === "object" ? section(b) : `#${b}`;
}

function section(s: Section): string {
  return `${s.title}(${s.blocks.map(words).join(" ")})`;
}

export function sections(n: i64): string {
  const small: Section = { title: "small", blocks: ["w", n] };
  const top: Section = {
    title: "top",
    blocks: [small, "between", [{ words: "a", under: small }, { words: "b", under: null }], n * 2],
  };
  const one = cell<Block>(n % 2 === 0 ? "only" : top).get();
  return `${section(cell(top).get())} ${words(one)}`;
}

export function generic(n: i64, x: number): string {
  const a: Tree<i64> = { value: n, kids: [{ value: 2, kids: [] }] };
  const b: Tree<string | number> = { value: x, kids: [{ value: "t", kids: [] }] };
  const p = cell(a).get();
  const q = cell(b).get();
  const v = q.kids[0]!.value;
  return `${p.value + p.kids[0]!.value} ${typeof v === "string" ? v : "?"} ${typeof q.value === "number" ? q.value + 1 : 0}`;
}

export function folders(n: i64): string {
  const inner: Folder = { files: { a: n }, folders: {}, parent: null };
  const outer: Folder = { files: { b: 2, c: 3 }, folders: { inner }, parent: [inner, n] };
  const got = cell(outer).get();
  got.folders["inner"]!.files["z"] = 1;
  const kept = Object.keys(got.folders["inner"]!.files).join("") + Object.keys(inner.files).join("");
  return `${kept} ${Object.values(got.files).join()} ${got.parent?.[0].files["a"] ?? -1} ${got.parent?.[1] ?? -1}`;
}

export function changed(n: i64): string {
  const c = cell(build(2, 1));
  for (let i = 0; i < n % 6; i++) {
    const next = c.get();
    next.kids.push({ id: i, name: `k${i}`, kids: [c.get()] });
    if (count(next) < 400) c.set(next);
  }
  return `${count(c.get())}`;
}
