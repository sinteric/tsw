interface Cond {
  field: string;
  op: i64;
}
type N = Cond | { and: N[] } | { or: N[]; note?: string };
type Small = { a: i64 } | { a: i64; b: string };
type Rule = { kind: "x"; when: N } | { kind: "y" };
export function read(k: i64): string {
  const texts = [
    `{"and":[{"field":"a","op":1},{"or":[],"note":"n","extra":{"and":[]}}]}`,
    `{"field":"a"}`,
    `{"and":[],"or":[]}`,
    `{}`,
    `[]`,
    `{"field":"a","op":"x"}`,
    `{"op":3,"x":[{"or":2}],"field":"z"}`,
    `{"or":[{"and":[{"field":"q","op":2,"or":[]}]}]}`,
    `{"or":[],"note":4}`,
    `null`,
    `{"and":[],"and":[]}`,
  ];
  const r = parseJson<N>(texts[k % texts.length]!);
  if (!r.ok) return r.error.slice(0, 6);
  const n: N = r.value;
  return JSON.stringify(n);
}
export function small(k: i64): string {
  const texts = [
    `{"a":1}`,
    `{"a":1,"b":"x"}`,
    `{"b":"x"}`,
    `{"b":1,"a":2}`,
    `"s"`,
    `{"a":1,"c":3}`,
  ];
  const r = parseJson<Small | string>(texts[k % texts.length]!);
  if (!r.ok) return r.error.slice(0, 6);
  const v = r.value;
  return typeof v === "string" ? v : "b" in v ? v.b + String(v.a) : String(v.a);
}
export function rule(): string {
  const all: Rule[] = [
    { kind: "x", when: { or: [{ field: "a", op: 1 }], note: "k" } },
    { kind: "y" },
  ];
  const back = parseJson<Rule[]>(JSON.stringify(all, null, 2));
  if (!back.ok) return back.error;
  const list: Rule[] = back.value;
  return JSON.stringify(list);
}
