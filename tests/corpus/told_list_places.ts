type Doc = { readonly tags: unknown; name: string };
declare function laterText(f: () => string): void;
declare function loadNum(id: i64): Promise<i64>;
const isText = (value: unknown): value is string => typeof value === "string";
const isTexts = (value: unknown): value is readonly string[] =>
  Array.isArray(value) && value.every(isText);
const everyText = (value: readonly unknown[]): value is readonly string[] => value.every(isText);

function orElse(value: unknown, other: readonly string[]): readonly string[] {
  return isTexts(value) ? value : other;
}
export function picks(n: i64): string {
  const all: unknown[] = [["a", `b${n}`], 5, null, "x", [1], []];
  return all.map((x) => orElse(x, ["none"]).join("+")).join();
}
export function kept(n: i64): string {
  const all: unknown[] = [["a", `b${n}`], 5, null, "x", [1], []];
  const lists = all.filter(isTexts);
  const found = all.find(isTexts);
  return `${lists.length} ${lists.map((x) => x.join("+")).join()} ${found?.join() ?? "-"}`;
}
export function inField(n: i64): string {
  const doc: Doc = { tags: ["t", `u${n}`], name: "d" };
  if (!isTexts(doc.tags)) return "no";
  const [first, ...rest] = doc.tags;
  const own = [...doc.tags];
  own.push("new");
  return `${first ?? ""} ${rest.join()} ${own.join()} ${doc.tags.length} ${JSON.stringify(doc)}`;
}
export function listed(n: i64): string {
  const xs: readonly unknown[] = ["a", `b${n}`];
  if (!everyText(xs)) return "no";
  const up = xs.map((x) => x.toUpperCase());
  return up.join() + (xs[1] ?? "") + (xs.at(-1) ?? "");
}
export async function waits(n: i64): Promise<string> {
  const v: unknown = ["a", `b${n}`];
  if (!isTexts(v)) return "no";
  const got = await loadNum(n);
  return `${v.join()} ${got} ${v.length} ${v[0] ?? ""}`;
}
export function each(n: i64): string {
  const v: unknown = n > 2 ? ["a", "b"] : n;
  const t = isTexts(v) ? v : ["c"];
  const u = isTexts(v) && v.length > 1 ? v[1] : "z";
  return `${t.join()} ${u ?? ""} ${isTexts(v) ? `${v.join()}` : "?"}`;
}

export function picked(n: i64): string {
  const v: unknown = n > 1 ? ["a", "b"] : ["c"];
  const other: unknown = isTexts(v) ? v : ["else"];
  if (!isTexts(v)) return "no";
  const [last] = v.toReversed();
  const seen = new Set(v);
  const places = v.entries();
  let out = "";
  for (const [i, s] of places) out += `${i}${s}`;
  return `${other === v} ${last ?? ""} ${seen.size} ${out} ${v.indexOf("b")} ${v.slice(1).join()}`;
}

export function stays(n: i64): string {
  const list: unknown[] = ["a", `b${n}`];
  const v: unknown = list;
  if (!isTexts(v)) return "no";
  const f = () => `${v.length} ${v.join()}`;
  list.push("c");
  return `${f()} ${(() => v.length)()}`;
}
function made(list: unknown[]): () => string {
  const v: unknown = list;
  if (!isTexts(v)) return () => "no";
  return () => `${v.length} ${v.join()} ${v === v}`;
}
export function leaves(n: i64): string {
  const list: unknown[] = ["a", `b${n}`];
  const f = made(list);
  list.push("c");
  return f();
}
export function deeper(n: i64): string {
  const list: unknown[] = ["a", `b${n}`];
  const v: unknown = list;
  if (!isTexts(v)) return "no";
  const f = () => {
    const g = () => (n > 2 ? v.join("+") : `${v[1] ?? ""}`);
    return `${g()} ${v === list}`;
  };
  list.push("c");
  const w: typeof v = v;
  return f() + w.join();
}
export function heard(n: i64): void {
  const list: unknown[] = ["a", `b${n}`];
  const v: unknown = list;
  if (!isTexts(v)) return;
  laterText(() => `${v.join("+")} ${v.length} ${v === list}`);
  list.push("c");
}
