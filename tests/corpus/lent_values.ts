type Color = { r: i64; g: i64; b: i64 };
type Row = { id: i64; name: string; tags: string[]; at: Color | null };
type Spot = { x: i64; y: i64 };
type Shape = { kind: "dot"; at: Color } | { kind: "line"; from: Color; to: Color };
interface Named {
  name: string;
}

const HERE: Spot = { x: 4, y: 3 };
const WHITE: Color = { r: 255, g: 254, b: 253 };
const BLACK: Color = { r: 0, g: 1, b: 2 };
const ALL: Color[] = [WHITE, BLACK, { r: 9, g: 8, b: 7 }];
const ROWS: Row[] = [
  { id: 3, name: "c", tags: ["x", "y"], at: WHITE },
  { id: 1, name: "a", tags: [], at: null },
  { id: 2, name: "b", tags: ["x"], at: BLACK },
  { id: 1, name: "d", tags: ["z"], at: null },
];
const SHAPES: Shape[] = [
  { kind: "dot", at: WHITE },
  { kind: "line", from: BLACK, to: WHITE },
];
const SEATS: Map<string, Row> = new Map([["first", { id: 7, name: "g", tags: ["q"], at: null }]]);
const PRICES: Record<string, i64[]> = { a: [1, 2], b: [3] };
const GRID: i64[][] = [[1, 2, 3], [4, 5, 6]];

function light(c: Color): i64 {
  return c.r + c.g + c.b;
}

function lighter(a: Color, b: Color): Color {
  return light(a) > light(b) ? a : b;
}

function mix(a: Color, b: Color): Color {
  return { r: idiv(a.r + b.r, 2), g: idiv(a.g + b.g, 2), b: idiv(a.b + b.b, 2) };
}

function best(rows: Row[]): Row | null {
  let out: Row | null = null;
  for (const r of rows) {
    if (out === null || r.id > out.id) out = r;
  }
  return out;
}

function above(rows: Row[], least: i64): Row[] {
  const out: Row[] = [];
  for (const r of rows) {
    if (r.id >= least) out.push(r);
  }
  return out;
}

function grouped(rows: Row[]): Map<i64, Row[]> {
  const out = new Map<i64, Row[]>();
  for (const r of rows) {
    const own = out.get(r.id) ?? [];
    own.push(r);
    out.set(r.id, own);
  }
  return out;
}

function rowsByName(rows: Row[]) {
  const out = [...rows];
  out.sort((a: Row, b: Row) => (a.name < b.name ? 1 : -1));
  return out;
}

function tagsOf(rows: Row[]): string[] {
  const seen = new Set<string>();
  for (const { tags } of rows) for (const t of tags) seen.add(t);
  return [...seen];
}

function moved(r: Spot, by: i64): Spot {
  const copy: Spot = { ...r };
  copy.x += by;
  return copy;
}

function size(s: Shape): i64 {
  switch (s.kind) {
    case "dot":
      return light(s.at);
    case "line":
      return light(s.from) - light(s.to);
  }
}

function seat(m: Map<string, Row>, key: string): string {
  const r = m.get(key);
  return r ? `${r.name}${r.tags.length}` : "none";
}

function prices(p: Record<string, i64[]>): i64 {
  let sum = 0;
  for (const key of Object.keys(p)) for (const n of p[key] ?? []) sum += n;
  return sum;
}

function flat(grid: i64[][]): i64[] {
  const out: i64[] = [];
  for (const line of grid) for (const n of line) out.push(n);
  return out;
}

function depth(c: Color, n: i64): i64 {
  return n <= 0 ? light(c) : depth(c, n - 1) + 1;
}

function even(c: Color, n: i64): boolean {
  return n === 0 ? c.r > 0 : odd(c, n - 1);
}

function odd(c: Color, n: i64): boolean {
  return n === 0 ? c.r < 0 : even(c, n - 1);
}

function sum(first: Color, ...rest: Color[]): i64 {
  return rest.reduce((n: i64, c: Color) => n + light(c), light(first));
}

function maybe(c?: Color): i64 {
  return c?.r ?? -1;
}

function pick<T>(xs: T[], at: i64): T | null {
  return xs[at] ?? null;
}

function named<T extends Named>(x: T): string {
  return x.name;
}

function reader(c: Color): () => i64 {
  return () => c.g;
}

function* walk(rows: Row[]): Generator<string> {
  for (const r of rows) yield r.name;
}

class Meter {
  private n: i64;

  constructor(start: Color) {
    this.n = light(start);
  }

  add(c: Color): i64 {
    this.n += light(c);
    return this.n;
  }

  static of(all: Color[]): Meter {
    const m = new Meter(all[0]!);
    for (const c of all) m.add(c);
    return m;
  }

  get total(): i64 {
    return this.n;
  }
}

export function plain(n: i64): string {
  const own: Color = { r: n, g: 0, b: 0 };
  own.g = 5;
  const m = mix(WHITE, BLACK);
  m.r = n;
  return `${light(WHITE)} ${light(own)} ${m.r} ${lighter(WHITE, own).g} ${lighter(own, own).r} ${depth(WHITE, 3)} ${even(WHITE, 4)}`;
}

export function rows(n: i64): string {
  const found = above(ROWS, n);
  const same = grouped(ROWS).get(1) ?? [];
  const names = rowsByName(ROWS).map((r) => r.name).join("");
  const next = moved(HERE, n);
  next.y = 5;
  return `${best(ROWS)?.name ?? "-"} ${found.length} ${same.map((r) => r.name).join("+")} ${names} ${tagsOf(ROWS).join("")} ${next.x}${next.y}${HERE.x}`;
}

export function others(n: i64): string {
  const at = SHAPES.map(size).join(",");
  return `${at} ${seat(SEATS, "first")} ${seat(SEATS, "last")} ${prices(PRICES)} ${flat(GRID).join("")} ${maybe(WHITE)} ${maybe()} ${pick(ALL, n)?.b ?? -1} ${named(ROWS[1]!)} ${reader(WHITE)()} ${[...walk(ROWS)].join("")}`;
}

export function calls(n: i64): string {
  const meter = new Meter(WHITE);
  meter.add(BLACK);
  const twice = (c: Color): i64 => c.g * 2 + n;
  function inner(c: Color, k: i64): i64 {
    return k <= 0 ? twice(c) : inner(c, k - 1);
  }
  const by = ALL.map(light).concat(ALL.map(twice), ALL.map((c: Color) => c.b));
  return `${meter.total} ${Meter.of(ALL).total} ${sum(WHITE, BLACK)} ${sum(BLACK, ...ALL)} ${twice(WHITE)} ${inner(BLACK, 3)} ${by.join("-")} ${ALL.filter((c: Color) => light(c) > n).length}`;
}

export function held(n: i64): string {
  let last: Readonly<Color> = WHITE;
  const seen: Color[] = [{ r: 1, g: 1, b: 1 }];
  seen.push({ ...last });
  seen[1]!.r = n;
  last = seen[0]!;
  return `${WHITE.r} ${seen[1]!.r} ${last.r}`;
}

function* walkRows(rows: Row[]): Generator<Row> {
  for (const r of rows) if (r.tags.length > 0) yield r;
}

function byId(rows: Row[]): Map<i64, Row> {
  const out = new Map<i64, Row>();
  for (const r of rows) out.set(r.id, r);
  return out;
}

function underName(rows: Row[]): Record<string, Row> {
  const out: Record<string, Row> = {};
  for (const r of rows) out[r.name] = r;
  return out;
}

export function collected(n: i64): string {
  const walk = walkRows(ROWS);
  const first = walk.next().value?.name ?? "none";
  const rest = [...walk].map((r) => r.name).join("");
  const map = byId(ROWS);
  map.set(n, { id: n, name: `n${n}`, tags: [], at: null });
  map.delete(1);
  const names = underName(ROWS);
  names["z"] = { id: n, name: "z", tags: ["t"], at: WHITE };
  let text = `${first} ${rest} ${map.size}`;
  for (const [id, r] of map) text += ` ${id}${r.name}${r.at?.r ?? -1}`;
  for (const [key, r] of Object.entries(names)) text += ` ${key}${r.tags.length}`;
  return text;
}
