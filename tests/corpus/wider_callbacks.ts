type Wide = { z: string; d: f64; k?: i64 };
type Part = { k?: i64; d: f64 };
type Held = { z: i64; a: Wide };
type Inner = { a: Part };

class Kit {
  a: i64 = 3;
  h: string = "x";
  k?: i64 = 5;
  d: f64 = 6.5;
}

const FIRST: Wide = { z: "a", d: 2.5, k: 4 };

function shown(x: Readonly<Part>): string {
  return `${x.k ?? -1}/${x.d}`;
}

function plain(x: Part): string {
  return `${x.d}/${x.k ?? -1}`;
}

function larger(a: Readonly<Part>, b: Readonly<Part>): f64 {
  return b.d - a.d;
}

function inner(x: Readonly<Inner>): f64 {
  return x.a.d;
}

export function named(n: i64): string {
  const kit = new Kit();
  kit.k = n;
  return [kit, new Kit()].map(shown).join() + [kit].map(plain).join() + [FIRST].map(shown).join();
}

export function written(n: i64): f64 {
  const xs: Wide[] = [{ z: "b", d: 1.5 }, { z: "c", d: 7.25, k: n }];
  const most = xs.reduce((sum, x: Readonly<Part>) => sum + x.d, 0);
  return most + (xs.find((x: Readonly<Part>) => x.k === n)?.d ?? 0);
}

export function sorted(n: i64): string {
  const xs: Wide[] = [{ z: "b", d: 1.5 }, { z: "c", d: 7.25, k: n }, { z: "d", d: 3.5 }];
  xs.sort(larger);
  return xs.map((x) => x.z).join("");
}

export function within(n: i64): f64 {
  const xs: Held[] = [{ z: n, a: { z: "e", d: 4.5 } }];
  const read = (x: Readonly<Inner>): f64 => x.a.d * 2;
  return xs.map(inner)[0]! + xs.map(read)[0]!;
}

type Named = { name: string; size: i64 };

function isNamed(row: Named | null): row is Named {
  return row !== null && row.name !== "";
}

export function guarded(n: i64): string {
  const all = [{ name: "a", size: n }, null, { name: "", size: 2 }, { name: "b", size: 3 }];
  const rows: Named[] = all.filter(isNamed);
  return rows.map((r) => `${r.name}${r.size}`).join();
}
