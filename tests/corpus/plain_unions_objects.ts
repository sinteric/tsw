class El {
  tag: string;
  kids: (El | string | number)[] = [];
  constructor(tag: string) {
    this.tag = tag;
  }
  add(k: El | string | number): El {
    this.kids.push(k);
    return this;
  }
  text(): string {
    const inner = this.kids.map((k) => (k instanceof El ? k.text() : `${k}`));
    return `<${this.tag}>${inner.join("")}</${this.tag}>`;
  }
}

export function tree(n: i64): string {
  return new El("a").add("x").add(n).add(new El("b").add(2.5)).text();
}

type Ev = { kind: "key"; key: string } | { kind: "click"; x: i64 } | string;
function ev(e: Ev): string {
  if (typeof e === "string") return e;
  switch (e.kind) {
    case "key":
      return e.key;
    case "click":
      return e.x.toString();
  }
}

export function events(n: i64): string {
  const all: Ev[] = ["s", { kind: "key", key: "K" }, { kind: "click", x: n }];
  return all.map(ev).join();
}

type Style = { color: string } | string | null;
const STYLES: Style[] = [{ color: "red" }, "blue", null];
export function styles(n: i64): string {
  let out = "";
  for (const s of STYLES) {
    if (s === null) {
      out += "-";
      continue;
    }
    out += typeof s === "object" ? s.color : s;
  }
  const s = STYLES[n % 3] ?? "none";
  out += typeof s === "string" ? s.length.toString() : s.color.length.toString();
  return out;
}

export function datesAndMaps(n: i64): string {
  const when: Temporal.PlainDate | string | Map<string, i64> =
    n > 1 ? "x" : n > 0 ? new Map([["a", n]]) : Temporal.PlainDate.from("2026-12-26");
  if (when instanceof Temporal.PlainDate) return `d${when}`;
  if (when instanceof Map) return `m${when.size}`;

  return when;
}

class Bad extends Error {
  code: i64;
  constructor(code: i64) {
    super("bad");
    this.code = code;
    this.name = "Bad";
  }
}

export function errors(n: i64): string {
  const r: Bad | string | i64[] = n > 1 ? new Bad(n) : n > 0 ? "t" : [n];
  return r instanceof Bad
    ? r.message + r.code.toString()
    : typeof r === "string"
      ? r
      : r.length.toString();
}

export function functions(n: i64): string {
  const f: (() => string) | string = n > 1 ? () => "called" + n.toString() : "plain";
  const g = typeof f === "function" ? f() : f;
  const h: ((a: string) => string) | null | boolean = n > 1 ? (a) => a + "!" : n > 0 ? null : false;
  return g + (typeof h === "function" ? h("q") : `${h ?? "nil"}`);
}

export function opposites(n: i64): boolean {
  const a: i64[] | string = n > 1 ? "x" : [1];
  const b: decimal | string = n > 1 ? "x" : decimal("1.5");
  return Array.isArray(a) === (typeof b === "object");
}

export function recordValues(n: i64): string {
  const sizes: Record<string, string | number> = { a: 1, b: "two" };
  sizes["c"] = n;
  let out = "";
  for (const [k, v] of Object.entries(sizes)) out += `${k}:${typeof v}=${v};`;
  return out;
}

type Id = string | i64;
type Look = { color: string; size?: number | "auto" };
type Row = {
  id: Id;
  tags: string[] | string;
  n: number | boolean | null;
  s: Look | string;
  one: "a" | "b" | 3;
};
export function json(n: i64): string {
  const rows: Row[] = [
    { id: "x", tags: ["a"], n: 1.5, s: { color: "r", size: "auto" }, one: "b" },
    { id: n, tags: "t", n: true, s: "red", one: 3 },
    { id: 0, tags: [], n: null, s: { color: "q", size: 2 }, one: "a" },
  ];
  const text = JSON.stringify(rows);
  const back = parseJson<Row[]>(text);
  if (!back.ok) return back.error;
  const v: Row[] = back.value;
  let out = text === JSON.stringify(v) ? "same" : "other";
  for (const r of v) {
    out += typeof r.id + typeof r.tags + typeof r.s + `${r.one}`;
  }
  return out;
}
