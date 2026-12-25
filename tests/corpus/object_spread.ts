type State = { count: i64; items: { id: i64; label: string; done: boolean }[]; filter: "all" | "open" };
type Action = { type: "add"; label: string } | { type: "toggle"; id: i64 } | { type: "show"; filter: "all" | "open" };
function reduce(s: State, a: Action): State {
  switch (a.type) {
    case "add": return { ...s, count: s.count + 1, items: [...s.items, { id: s.count, label: a.label, done: false }] };
    case "toggle": return { ...s, items: s.items.map((i) => (i.id === a.id ? { ...i, done: !i.done } : i)) };
    case "show": return { ...s, filter: a.filter };
  }
}
function load(ok: boolean): { ok: boolean; reason: string | null } {
  if (ok) return { ok, reason: null };
  return { ok: false, reason: "no" };
}
export function f(k: i64): string {
  let s: State = { count: 0, items: [], filter: "all" };
  const acts: Action[] = [{ type: "add", label: "a" }, { type: "add", label: "b" }, { type: "toggle", id: k }, { type: "show", filter: "open" }];
  for (const a of acts) s = reduce(s, a);
  const shown = s.items.filter((i) => s.filter === "all" || !i.done);
  const r = load(k > 0);
  const pair = { left: shown, right: { ...r, n: k } };
  const { left, right: { ok, ...others } } = pair;
  let a = "", rest = { reason: r.reason, n: k };
  ({ ok: r.ok, ...rest } = pair.right);
  return `${s.count} ${s.items.map((i) => `${i.label}${i.done}`).join()} ${left.length} ${ok} ${others.n} ${others.reason ?? "null"} ${rest.n}${a}`;
}
