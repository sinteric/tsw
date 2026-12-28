interface Condition {
  field: string;
  value: string | null;
}
type Node = Condition | { and: Node[] } | { readonly or: Node[] };
const ALL: Node = { and: [{ field: "x", value: null }, { or: [] }] };
const LIST: readonly Node[] = [{ and: [] }, { field: "z", value: "1" }, { or: [{ and: [] }] }];
function render(n: Readonly<Node>): string {
  if ("and" in n) return `(${n.and.map(render).join(" and ")})`;
  if ("or" in n) return `(${n.or.map(render).join(" or ")})`;
  return `${n.field}=${n.value ?? "nothing"}`;
}
function plain(n: Node): n is Condition {
  return !("and" in n || "or" in n);
}
class Named {
  constructor(
    public field: string,
    public value: string | null,
    private readonly note = "n",
  ) {}
  show(): string {
    return this.note;
  }
}
type Wide = { field: string; value: string | null; size: number };
function asNode(w: Wide): Node {
  return w;
}
export function run(): string {
  const n: Node = { and: [{ field: "a", value: "b" }, { or: [{ field: "c", value: null }] }] };
  const named: Node = new Named("cls", "v");
  const w: Node = asNode({ field: "w", value: "1", size: 3 });
  return [
    render(n),
    render(ALL),
    LIST.map(render).join(),
    render(named),
    render(w),
    [n, w, named]
      .filter(plain)
      .map((c) => c.field)
      .join(),
  ].join("|");
}
export function count(): i64 {
  const xs: Node[] = [];
  for (let i = 0; i < 10; i++)
    xs.push(
      i % 3 === 0 ? { and: xs.slice() } : i % 3 === 1 ? { or: [] } : { field: `${i}`, value: null },
    );
  let k = 0;
  for (const x of xs) {
    const isAnd = "and" in x;
    if (isAnd) k += 100;
    k += "or" in x ? 1 : "field" in x ? 10 : 0;
  }
  return k;
}
