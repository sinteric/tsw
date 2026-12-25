type Row = { id: i64; tags: string[] };
type Named = { id: i64; tags: string[] };
type Shape = { kind: "dot"; at: i64[] } | { kind: "none" };

const BASE: Row = { id: 7, tags: ["base", "row"] };
const TAGS: string[] = ["x", "y", "z"];
const DOTS: i64[] = [1, 2, 3];

function size(r: Readonly<Row>): i64 {
  return r.id * 10 + r.tags.length;
}

function sizes(rs: readonly Readonly<Row>[]): i64 {
  let out: i64 = 0;
  for (const r of rs) {
    out += size(r);
  }
  return out;
}

function dots(s: Readonly<Shape> | null): i64 {
  if (s === null || s.kind === "none") {
    return 0;
  }
  return s.at.length;
}

function read(f: () => Readonly<Row>): i64 {
  return size(f());
}

function given(f: (r: Row) => i64): i64 {
  return f({ id: 1, tags: ["a"] });
}

function listed(f: () => readonly string[]): string {
  return f().join("-");
}

function names(all: readonly (() => Readonly<Named>)[]): string {
  return all.map((f) => f().tags.join("+")).join(" ");
}

export function literals(n: i64): i64 {
  const nested = sizes([{ id: n, tags: TAGS }, BASE, { ...BASE, id: 2 }]);
  const one: Readonly<Row> = { id: 1, tags: TAGS };
  const either = size(n > 1 ? { id: 1, tags: TAGS } : { id: 2, tags: [] });
  return nested * 1000 + size(one) * 10 + either;
}

export function shapes(n: i64): i64 {
  return dots({ kind: "dot", at: DOTS }) * 10 + dots(n > 0 ? { kind: "dot", at: [n] } : null);
}

export function results(n: i64): i64 {
  const made: () => Row = () => ({ id: n, tags: [] });
  return read(made) * 1000 + read(() => BASE);
}

export function parameters(): i64 {
  const wide: (r: Readonly<Row>) => i64 = (r) => size(r);
  return given(wide) * 1000 + given(size) * 10 + given((r: Readonly<Row>) => r.id);
}

export function lists(): string {
  const own: () => string[] = () => ["p", "q"];
  return `${listed(own)} ${listed(() => TAGS)}`;
}

export function stored(n: i64): string {
  const all: (() => Readonly<Named>)[] = [() => BASE, () => ({ id: n, tags: ["n"] })];
  const more: () => Named = () => ({ id: n, tags: ["more", "tags"] });
  return `${names(all)} ${names([...all, more])}`;
}

export function local(): i64 {
  function count(r: Readonly<Row>): i64 {
    return r.tags.length;
  }
  const f: (r: Row) => i64 = count;
  return f({ id: 1, tags: ["a", "b"] }) * 10 + given(count);
}
