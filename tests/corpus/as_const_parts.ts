type Task = { id: i64; tags: string[] };
const ONE = [["a", [1, 2]], ["b", [3]]] as const;
function f(p: readonly [i64, Task]): Task { p[1].tags.push("x"); return p[1]; }
function group<K extends string, V>(all: readonly (readonly [K, V])[]): Map<K, V> { return new Map(all); }
function make(id: i64): Task { return { id, tags: [] }; }
export function g(n: i64): string {
  const t: Task = { id: n, tags: [] };
  const p = [t.id, t] as const;
  f(p).id += 4;
  const o = { a: t, b: [t, t], c: "x", d: { e: t, f: [1, 2] } } as const;
  o.a.id += 1;
  o.b[0].id += 1;
  o.d.e.tags.push("d");
  const [first, ...rest] = o.b;
  first.id += 1;
  rest[0].id += 1;
  const m = new Map([t].map((t) => [t.id, t] as const));
  const back: Task | null = m.get(n + 8) ?? null;
  if (back !== null) back.tags.push("back");
  const g = group([["one", t] as const, ["two", make(7)] as const]);
  const two = g.get("two");
  if (two) two.id += 1;
  const wide: { readonly a: Task; readonly c: string } = { ...o };
  wide.a.id += 1;
  const again = { ...o, c: "y" };
  again.c = "z";
  again.a.id += 1;
  return `${t.id} ${t.tags.join("+")} ${two?.id ?? 0} ${again.c}${o.c} ${ONE[0][1][0]}`;
}
