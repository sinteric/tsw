type Row = { name: string; note: string | null };
type Shape = { kind: "circle"; r: f64 } | { kind: "box"; w: f64; h: f64 } | { kind: "dot" };
type Theme = "light" | "dark" | "system";

class Animal {
  readonly name: string;
  constructor(name: string) {
    this.name = name;
  }
}

class Missing extends Error {
  readonly id: i64;
  constructor(id: i64) {
    super(`no ${id}`);
    this.id = id;
  }
}

function isRow(x: Row | null): x is Row {
  return x !== null;
}

const isTheme = (value: string): value is Theme => value === "light" || value === "dark" || value === "system";

function isRound(s: Shape): s is Extract<Shape, { kind: "circle" }> {
  if (s.kind === "circle") return true;
  return false;
}

function isText(x: string | i64 | null): x is string {
  return typeof x === "string";
}

function isMissing(e: unknown): e is Missing {
  return e instanceof Missing;
}

function there<T>(x: T | null): x is T {
  return x !== null;
}

function isNoted(at: i64, row: Row | null): row is Row {
  const noted = row !== null && row.note !== null;
  return noted && at >= 0;
}

class Book {
  #rows: (Row | null)[];
  constructor(rows: (Row | null)[]) {
    this.#rows = rows;
  }
  #has(x: Row | null): x is Row {
    return x !== null && x.name !== "";
  }
  names(): string {
    let out = "";
    for (const row of this.#rows) {
      if (this.#has(row)) out += row.name;
    }
    return out;
  }
  static full(x: Row | null): x is Row {
    return x !== null && x.note !== null;
  }
}

function rows(n: i64): (Row | null)[] {
  return [null, { name: "a", note: null }, { name: `b${n}`, note: "x" }, n > 2 ? { name: "", note: "y" } : null];
}

export function named(n: i64): string {
  const all = rows(n);
  const kept: Row[] = all.filter(isRow);
  const first = all[n % 4] ?? null;
  const own = isRow(first) ? first.name : "none";
  if (!isRow(first)) return `${kept.length} ${own}`;
  return `${kept.map((r) => r.name).join()} ${own} ${first.note ?? "-"} ${new Book(all).names()}`;
}

export function themes(text: string): string {
  const all = text.split(",");
  const known: Theme[] = all.filter(isTheme);
  const theme: Theme = isTheme(text) ? text : "system";
  const first: Theme | null = all.find(isTheme);
  return `${known.join("+")} ${theme} ${first ?? "none"}`;
}

export function shapes(n: i64): string {
  const all: Shape[] = [{ kind: "circle", r: 2 }, { kind: "box", w: 2, h: 3 }, { kind: "dot" }];
  const s = all[n % 3]!;
  const round = all.filter(isRound).map((c) => c.r.toString()).join();
  const boxes = all.filter((s) => s.kind === "box").map((b) => (b.w * b.h).toString()).join();
  if (isRound(s)) return `r${s.r} ${round} ${boxes}`;
  if (s.kind === "box") return `w${s.w}`;
  return s.kind;
}

export function mixed(n: i64): string {
  const all: (string | i64 | null)[] = ["a", n, null, "b", 3];
  const texts: string[] = all.filter(isText);
  const inferred: string[] = all.filter((x) => typeof x === "string");
  const left: (string | i64)[] = all.filter((x) => x !== null);
  const x = all[n % 5] ?? null;
  const said = isText(x) ? x.toUpperCase() : x === null ? "null" : (x + 1).toString();
  return `${texts.join("")} ${inferred.length} ${left.length} ${said}`;
}

export function caught(n: i64): string {
  try {
    if (n > 1) throw new Missing(n);
    throw new Error("other");
  } catch (e) {
    return isMissing(e) ? `${e.id} ${e.message}` : e instanceof Error ? e.message : "";
  }
}

export function generic(n: i64): string {
  const some = [n > 1 ? n : null, 4, null, 0].filter((x) => there(x));
  const texts = ["a", null, "", n > 2 ? "c" : null].filter((x) => there(x));
  const nums: i64[] = [n > 1 ? n : null, 4, null, 0].filter((x) => x !== null);
  const own = n > 3 ? "x" : null;
  return `${some.length} ${texts.length} ${nums.join()} ${there(own) ? own.length : -1}`;
}

export function second(n: i64): string {
  const all = rows(n);
  const row = all[n % 4] ?? null;
  const here = (x: Row | null): x is Row => x !== null && x.name.length > 0;
  function longer(x: Row | null): x is Row {
    return here(x) && x.name.length > n % 2;
  }
  const kept: Row[] = all.filter((x): x is Row => x !== null && x.note !== null);
  const named = all.filter(here).length + all.filter(longer).length;
  const static_ = all.filter((x) => Book.full(x)).length;
  return `${isNoted(n, row) ? row.name : "-"} ${kept.length} ${named} ${static_} ${longer(row) ? row.name : "+"}`;
}

export function truthy(text: string): string {
  const parts = text.split(" ").filter(Boolean);
  const all: (Row | null)[] = rows(text.length);
  const there: Row[] = all.filter(Boolean);
  const flags = [true, false, text.length > 2].filter(Boolean).length;
  const numbers = [0, 1, text.length].filter(Boolean);
  const some = parts.some(Boolean);
  const every = text.split(" ").every(Boolean);
  const first = all.find(Boolean);
  return `${parts.join("|")} ${there.length} ${flags} ${numbers.join()} ${some} ${every} ${first?.name ?? "none"}`;
}

export function reduced(n: i64): string {
  const xs = [3, n, 7];
  const biggest = xs.reduce((a, b) => (a > b ? a : b));
  const sum = [n, 1, 2].reduce((a, b, i) => a + b * i);
  const half = [8, n, 2].reduce((a, b) => a / (b + 1.5));
  const words = ["a", "b", "c"].reduce((a, b) => b + a);
  const row = [{ name: "a", n: 1 }, { name: "b", n }].reduce((best, r) => (r.n > best.n ? r : best));
  const right = ["a", "b", "c"].reduceRight((a, b, i) => `${a}${b}${i}`);
  const one = [n].reduce((a, b) => a * b);
  const maybe = [n > 1 ? n : null, null, 4].reduce((a, b) => a ?? b);
  return `${biggest} ${sum} ${half.toFixed(3)} ${words} ${row.name} ${right} ${one} ${maybe ?? -1}`;
}

export function noElements(n: i64): i64 {
  const xs = [4, 5, 6].filter((x) => x > n);
  return xs.reduce((a, b) => a + b);
}

export function noneRight(n: i64): i64 {
  const xs = [4, 5, 6].filter((x) => x > n);
  return xs.reduceRight((a, b) => a - b);
}

export function animals(n: i64): string {
  const all: (Animal | string)[] = [new Animal("rex"), "tom", new Animal("bo")];
  const pets = all.filter((x) => x instanceof Animal);
  return pets.map((p) => p.name).join() + n.toString();
}
