type Cell = "x" | "o";
class Ring<T> {
  private readonly held: Array<T | null>;
  private at = 0;
  constructor(size: i64) {
    this.held = new Array<T>(size);
  }
  push(x: T): void {
    this.held[this.at % this.held.length] = x;
    this.at++;
  }
  all(): T[] {
    const out: T[] = [];
    for (const x of this.held) if (x !== null) out.push(x);
    return out;
  }
}
class Board {
  cells: (Cell | null)[] = new Array(9);
}
function squares(n: i64): Array<i64> {
  const out = new Array<i64>(n);
  for (let i = 0; i < n; i++) out[i] = i * i;
  return out.filter((x) => x !== null);
}
function buckets(names: string[], n: i64): string {
  const all = new Array<string[]>(n);
  for (const name of names) {
    const at = name.length % n;
    const b = all[at];
    if (b == null) all[at] = [name];
    else b.push(name);
  }
  return all.map((b, i) => `${i}:${b === null ? "-" : b.join("+")}`).join();
}
export function forms(n: i64): string {
  const r = new Ring<string>(3);
  for (const s of ["a", "b", "c", "d", "e"].slice(0, n)) r.push(s);
  const fs: (number | null)[] = new Array(n);
  const b = new Board();
  b.cells[4] = "x";
  const seen: Array<Array<boolean | null>> = [new Array(2), new Array(n)];
  seen[0]![1] = n > 2;
  let k = 0;
  new Array<i64>(n).forEach((x) => {
    if (x === null) k++;
  });
  return `${r.all().join()} ${b.cells.map((c) => c ?? ".").join("")} ${squares(n).join()} ${buckets(["ab", "c", "def", "gh"], n + 2)} ${k} ${seen.map((s) => s.map((x) => (x === null ? "n" : `${x}`)).join("/")).join()} ${JSON.stringify(fs)}`;
}
export function too_small(n: i64): i64 {
  return new Array<string>(n - 2).length;
}
export function not_whole(n: number): i64 {
  return new Array<string>(n / 2).length;
}
const EMPTY = new Array<i64>(4);
const GRID: Array<Array<i64 | null>> = [new Array(2), [1, null]];

function many<T>(n: i64, x: T): Array<T | null> {
  const out = new Array<T>(n);
  if (n > 0) out[0] = x;
  return out;
}

function all<T>(n: i64, x: T): T[] {
  return new Array<T>(n).fill(x);
}

type Sheet = { cells?: Array<string | null>; readonly title: string };

export function in_types(n: i64): string {
  const sheet: Sheet = { cells: new Array(n), title: "t" };
  const some: (string | null)[] | null = n > 1 ? null : new Array(n);
  const text: string | (i64 | null)[] = n > 1 ? "t" : new Array<i64>(n);
  let row = new Array<i64>(n);
  const first = row.length;
  row = many(n, 4);
  row.push(9);
  row = [...row, null, ...new Array<i64>(1)];
  const later = new Array<i64>(n);
  later.fill(5, 1);
  return [
    EMPTY.length,
    EMPTY[3] ?? -1,
    GRID.map((r) => r.map((x) => x ?? 0).join("/")).join("|"),
    sheet.cells?.length ?? -1,
    some?.length ?? -2,
    typeof text === "string" ? text : `${text.length}`,
    first,
    row.map((x) => x ?? "-").join(""),
    many<string>(n, "a").length,
    all(n, "b").join(""),
    later.map((x) => x ?? 0).join(""),
  ].join();
}

export function every_loop(n: i64): string {
  const xs = new Array<number>(n);
  for (let i = 0; i < n; i += 2) xs[i] = i / 4;
  let empty = 0;
  for (const x of xs) if (x === null) empty++;
  xs.forEach((x) => {
    if (x === null) empty += 10;
  });
  const folded = xs.reduce((sum, x) => sum + (x ?? 100), 0);
  const opened = xs.flatMap((x) => (x === null ? [] : [x, x]));
  return `${empty} ${folded} ${opened.length} ${xs.filter((x) => x === null).length} ${xs.some((x) => x === null)} ${xs.every((x) => x !== null)} ${xs.findIndex((x) => x === null)} ${[...xs].length} ${xs.slice(1).length} ${[...xs.entries()].length}`;
}

export function fibonacci(n: i64): i64 {
  const known = new Array<i64>(n + 1);
  const of = (k: i64): i64 => {
    if (k < 2) return k;
    const seen = known[k];
    if (seen != null) return seen;
    const made = of(k - 1) + of(k - 2);
    known[k] = made;
    return made;
  };
  return of(n);
}

type Entry = { key: string; value: i64 };

class Table {
  private slots = new Array<Entry>(4);
  private used = 0;

  private find(key: string, slots: Array<Entry | null>): i64 {
    let at = key.length % slots.length;
    for (;;) {
      const entry = slots[at];
      if (entry == null || entry.key === key) return at;
      at = (at + 1) % slots.length;
    }
  }

  set(key: string, value: i64): void {
    if (this.used * 2 >= this.slots.length) {
      const wider = new Array<Entry>(this.slots.length * 2);
      for (const entry of this.slots)
        if (entry !== null) wider[this.find(entry.key, wider)] = entry;
      this.slots = wider;
    }
    const at = this.find(key, this.slots);
    if (this.slots[at] == null) this.used++;
    this.slots[at] = { key, value };
  }

  text(): string {
    return this.slots
      .map((entry) => (entry === null ? "." : `${entry.key}${entry.value}`))
      .join("");
  }
}

export function table(n: i64): string {
  const all = new Table();
  for (const [i, key] of ["a", "b", "cc", "dd", "eee", "a", "ffff"].entries())
    if (i < n) all.set(key, i);
  return all.text();
}
