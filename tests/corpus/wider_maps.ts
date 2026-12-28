interface P {
  id: string;
  w: number;
}
interface N extends P {
  kids: N[];
  depth: number;
}
function tree(ps: P[], half: number): N[] {
  const m = new Map(ps.map((p) => [p.id, { ...p, kids: [] as N[], depth: 0 }]));
  const roots: N[] = [];
  for (const n of m.values()) {
    const up = m.get("a");
    if (up && up !== n) up.kids.push(n);
    else roots.push(n);
  }
  roots[0]!.depth = half;
  return roots;
}
export function nodes(k: i64): string {
  const t = tree(
    [
      { id: "a", w: 1 },
      { id: "b", w: k },
    ],
    0.5,
  );
  const scores = new Map([
    ["a", 0],
    ["b", 1],
  ]);
  for (const [name, n] of scores) scores.set(name, n + 0.5);
  return `${t.map((n) => `${n.id}${n.depth}${n.kids.map((x) => x.depth).join()}`).join()} ${[...scores.values()].join()}`;
}
export function more(k: i64): string {
  const seen = new Set([1, 2]);
  seen.add(k + 0.5);
  const at = new Map([[1, "a"]]);
  at.set(0.5, "b");
  const sums = new Map([["a", 0]]);
  for (const x of [0.5, 1]) sums.set("a", (sums.get("a") ?? 0) + x);
  let total = 0;
  sums.forEach((v, name) => {
    total += v;
  });
  return `${[...seen].join()} ${[...at.keys()].join()} ${sums.get("a") ?? -1} ${total}`;
}

export function typed(k: i64): string {
  const counts = new Map<string, i64>([["a", 0]]);
  counts.set("a", (counts.get("a") ?? 0) + k);
  const halves = new Map([["a", 0]]);
  for (const [name, n] of counts) halves.set(name, n / 2);
  const kept = new Map([["a", k]]);
  kept.set("b", idiv(k, 2));
  return `${counts.get("a") ?? -1} ${halves.get("a") ?? -1} ${[...kept.values()].join()}`;
}
