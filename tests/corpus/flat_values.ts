type Note = { t: string; at: i64 };
type C = { name: string; note?: Note; alias?: string; tags: string[]; w: number | null };
const mk = (n: i64): C[] => [
  { name: "a", note: { t: "x", at: n }, tags: ["p"], w: 1.5 },
  { name: "b", alias: "bb", tags: ["q", "r"], w: null },
];

export function a(n: i64): string {
  return (
    mk(n)
      .flatMap((c) => c.note ?? [])
      .map((x) => x.t)
      .join() +
    mk(n)
      .flatMap((c) => c.alias ?? [])
      .map((x) => `${x}`)
      .join()
  );
}

export function b(n: i64): string {
  return mk(n)
    .flatMap((c) => (c.tags.length > 1 ? c.tags : c.name))
    .join("/");
}

export function c(n: i64): string {
  const xs: { id: string; k?: i64 }[] = mk(n).flatMap((c) => {
    if (!c.note) return [];
    return { id: c.note.t };
  });
  xs.push({ id: "z", k: 1 });
  return xs.map((x) => `${x.id}${x.k ?? "-"}`).join();
}

export function d(n: i64): string {
  return (
    [1, 2, 3].flatMap((x) => (x % 2 === 0 ? [] : x * n)).join() +
    [1, 2, 3].flatMap((x, i) => (x > 1 ? x + 0.5 : i)).join()
  );
}

export function e(n: i64): i64 {
  return (
    [[1], [2, n]].flatMap((x) => x).length +
    [[1], [2, 3]].flatMap((x) => [x]).length +
    [1, 2].flatMap((x) => [[x, n]]).length
  );
}
type S = { kind: "a"; n: i64 } | { kind: "b"; s: string };

export function f(n: i64): string {
  const all: S[] = [n, 2].flatMap((x): S[] =>
    x > 1 ? [{ kind: "a", n: x }] : [{ kind: "b", s: "q" }],
  );
  const more: S[] = [n, 2].flatMap((x) => (x > 1 ? { kind: "a", n: x } : { kind: "b", s: "q" }));
  return JSON.stringify(all) + JSON.stringify(more);
}

export function g(n: i64): string {
  const rows = ["a", "b"];
  return (
    rows
      .flatMap((r, i) => {
        switch (i) {
          case 0:
            return [r, r];
          case 1:
            return r + "!";
          default:
            return [];
        }
      })
      .join() +
    `${mk(n)
      .flatMap((c) => c.w ?? [])
      .reduce((a, b) => a + b, 0)}`
  );
}

export function h(n: i64): string {
  const m = new Map<string, i64>([["a", n]]);
  return (
    ["a", "z"].flatMap((k) => m.get(k) ?? []).join() +
    ["a", "z"].flatMap((k) => (m.has(k) ? m.get(k)! : [])).join()
  );
}
const one = (x: i64): i64 | i64[] => (x > 1 ? [x, x] : x);

export function i(n: i64): string {
  return (
    [n, 1, 2].flatMap((x) => one(x)).join() +
    ["a b", "c"].flatMap((l) => l.split(" ")).join() +
    [1, 2].flatMap((x) => x > 1).join()
  );
}

type Card = { name: string; note?: Note; tags: string[] };

export function k(n: i64): string {
  const cs: Card[] = [
    { name: "a", note: { t: "x", at: n }, tags: ["p"] },
    { name: "b", tags: ["q", "r"] },
  ];
  const notes = cs.flatMap((c) => c.note ?? []);
  const names = cs.flatMap((c) => (c.tags.length > 1 ? c.tags : c.name));
  const some = cs.flatMap((c) => c.name);
  const cond = cs.flatMap((c) => (c.note ? [c.note.at] : []));
  const nums = [1, 2, 3].flatMap((x) => (x % 2 === 0 ? [] : x * n));
  const all = [[1], [2, 3]].flatMap((x) => x);
  const early = cs.flatMap((c) => {
    if (!c.note) return [];
    return { id: c.note.t };
  });
  return `${notes.length}${names.join()}${some.join()}${cond.join()}${nums.join()}${all.join()}${early.map((e) => e.id).join()}`;
}

function kept<T, U>(xs: T[], f: (x: T) => U | null): U[] {
  return xs.flatMap((x) => {
    const y = f(x);
    return y === null ? [] : [y];
  });
}

export function j(n: i64): string {
  return kept([n, 2], (x) => (x > 1 ? `s${x}` : null)).join();
}
