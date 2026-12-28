type Tree = { name: string; kids: Tree[] };
type Row = { id: i64; tags: string[] };
const TREE: Tree = { name: "a", kids: [{ name: "b", kids: [{ name: "c", kids: [] }] }, { name: "d", kids: [] }] };
const ROWS: Row[] = [{ id: 1, tags: ["a"] }, { id: 5, tags: [] }];

export function names(): string {
  const out: string[] = [];
  function walk(t: Tree): void {
    out.push(t.name);
    for (const k of t.kids) walk(k);
  }
  walk(TREE);
  return out.join("");
}

export function depth(n: i64): i64 {
  const deep = (t: Tree): i64 => t.kids.map(deep).reduce((a, b) => (a > b ? a : b), 0) + n;
  return deep(TREE) + TREE.kids.map(deep).length;
}

export function circle(n: i64): string {
  let steps = 0;
  function up(t: Tree, by: i64): string {
    steps += 1;
    return by <= 0 ? t.name : down(t, by - 1);
  }
  function down(t: Tree, by: i64): string {
    return t.kids.map((k) => up(k, by)).join("+") + t.name;
  }
  return `${up(TREE, n % 4)} ${down(TREE, 2)} ${steps}`;
}

export function last(): string {
  const find = (t: Tree, name: string): Tree | null => {
    if (t.name === name) return t;
    for (const k of t.kids) {
      const got = find(k, name);
      if (got) return got;
    }
    return null;
  };
  const mine: Tree = { name: "x", kids: [] };
  mine.name = "y";
  const own = find(mine, "y");
  if (own) own.name = "z";
  return `${find(TREE, "c")?.name ?? "-"} ${mine.name}`;
}
export function run(n: i64): i64 {
  function up(t: Tree, by: i64): i64 { return by <= 0 ? down(TREE, 0) : down(t, by - 1); }
  function down(t: Tree, by: i64): i64 { return by <= 0 ? t.kids.length : up(t, by - 1); }
  const over = (t: Tree, by: i64): i64 => (by <= 0 ? under(TREE, 0) : under(t, by - 1));
  const under = (t: Tree, by: i64): i64 => (by <= 0 ? t.kids.length : over(t, by - 1));
  return up(TREE, n % 5) + over(TREE, n % 3);
}
