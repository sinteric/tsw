type File = { type: "file"; name: string; size: i64 };
type Folder = { type: "folder"; name: string; items: TreeNode[] };
type TreeNode = File | Folder;
type Res = { ok: true; value: i64 } | { ok: false; reason: string };
interface Named { name: string }
interface Sized extends Named { size: i64; w: f64 | null }

function total(n: TreeNode): i64 {
  if (n.type === "file") return n.size;
  let sum: i64 = 0;
  for (const x of n.items) sum += total(x);
  return sum;
}
function div(a: i64, b: i64): Res {
  if (b === 0) return { ok: false, reason: "zero" };
  return { ok: true, value: idiv(a, b) };
}
function show(r: Res): string {
  if (!r.ok) return r.reason;
  return `${r.value}`;
}
function len(p: { name: string }): i64 { return p.name.length; }
export function f(a: i64): string {
  const tree: TreeNode = { type: "folder", name: "root", items: [{ type: "file", name: "a", size: a }, { type: "folder", name: "s", items: [{ type: "file", name: "b", size: 3 }] }] };
  const s: Sized = { size: 4, name: "abcd", w: 1.5 };
  const { name, ...rest } = s;
  const p = { x: a, y: "t", s };
  const q = { ...s, name: "zz" };
  return `${total(tree)} ${tree.name} ${show(div(a, 2))} ${show(div(a, 0))} ${len(s)} ${len(tree)} ${rest.size} ${rest.w ?? 0} ${name} ${p.y} ${p.s.name} ${q.name} ${len(q)} ${q.w ?? 0}`;
}
export function g(k: i64): string {
  const r = div(k, 3);
  switch (r.ok) {
    case true: return `v${r.value}`;
    case false: return r.reason;
  }
}
