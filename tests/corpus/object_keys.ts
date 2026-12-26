declare function later(f: () => i64): void;

type Size = "small" | "medium" | "large";
type Point = { x: i64; y: i64; z: i64 };
type Row = { id: i64; name: string; size: Size; due?: i64; tags: string[] };
type Mixed = { count: i64; share: number; note: string | null; done: boolean };
type Price = { net: decimal; gross: decimal };
type Shape =
  | { kind: "box"; w: i64; h: i64 }
  | { kind: "tall"; h: i64; w: i64; d: i64 };

const PIXELS = { small: 12, medium: 16, large: 20 } satisfies Record<Size, i64>;
const STEPS = { small: 1, medium: 2, large: 3 } as const;
const COLORS: { small: { ink: string }; medium: { ink: string }; large: { ink: string } } = {
  small: { ink: "#111" },
  medium: { ink: "#222" },
  large: { ink: "#333" },
};
const AXIS_NAMES = ["x", "y"];
const SMALL = PIXELS["small"];
const FIRST = AXIS_NAMES[1] ?? "none";
const NONE = AXIS_NAMES[4] ?? "none";
const SIZES: readonly Size[] = ["small", "medium", "large"];
const AXES = ["x", "y", "z"] as const;

class Counter {
  readonly name: string = "c";
  hits: i64 = 0;
  misses: i64 = 0;
  get both(): i64 {
    return this.hits + this.misses;
  }
  add(k: "hits" | "misses"): i64 {
    this[k] += 1;
    return this[k];
  }
}

function size(n: i64): Size {
  return SIZES[(n % 3 + 3) % 3] ?? "small";
}

function row(n: i64): Row {
  return { id: n, name: `r${n}`, size: size(n), tags: ["a", "b"] };
}

export function constants(n: i64): string {
  const s = size(n);
  const step: 1 | 2 | 3 = STEPS[s];
  return `${PIXELS[s]} ${SMALL} ${FIRST} ${NONE} ${step} ${COLORS[s].ink} ${SIZES.map((k) => PIXELS[k]).join()}`;
}

export function points(n: i64): i64 {
  const p: Point = { x: n % 100, y: 2, z: 3 };
  let sum = 0;
  for (const k of AXES) {
    p[k] += 1;
    p[k] *= 2;
    sum += p[k];
  }
  p["x"] = 7;
  const k = n % 2 === 0 ? "x" : "z";
  p[k] = p[k] - p["y"];
  p[k]++;
  return sum + p.x * 10 + p["y"] * 100 + p.z * 1000;
}

export function mixed(n: i64): string {
  const m: Mixed = { count: n, share: 0.5, note: n > 1 ? "n" : null, done: n > 0 };
  const keys: (keyof Mixed)[] = ["count", "share", "note", "done"];
  const all = keys.map((k) => {
    const v = m[k];
    if (typeof v === "string") return `text ${v}`;
    if (typeof v === "boolean") return v ? "yes" : "no";
    return v === null ? "none" : `${v}`;
  });
  const num = n > 2 ? "count" : "share";
  const v: number = m[num];
  return `${all.join()} ${v}`;
}

export function sorted(n: i64): string {
  const rows: Row[] = [row(n), row(5), row(2)];
  const by = (key: "name" | "size") => rows.toSorted((a, b) => (a[key] < b[key] ? -1 : a[key] > b[key] ? 1 : 0));
  return `${by("name").map((r) => r.id).join()} ${by("size").map((r) => r.id).join()}`;
}

export function optional(n: i64): string {
  const r = row(n);
  const k: "id" | "due" = n % 2 === 0 ? "id" : "due";
  const was = r[k] ?? -1;
  if (n > 1) r.due = n;
  const now = r[k];
  const more = now != null ? now + 1 : 0;
  return `${was} ${more} ${r["due"] ?? "-"} ${r.tags.length}`;
}

export function narrowed(k: Size | null, n: i64): string {
  if (k === null) return "none";
  if (k !== "small") return `${PIXELS[k]} ${STEPS[k]}`;
  const p: { a: i64 | null; b: i64 | null } = { a: null, b: n };
  const key = n > 0 ? "a" : "b";
  p[key] ??= 4;
  const got = p[key];
  return `${p[key]} ${got} ${p.a ?? "-"} ${p.b ?? "-"} ${PIXELS[k]}`;
}

export function shapes(n: i64): i64 {
  const s: Shape = n % 2 === 0 ? { kind: "box", w: n % 10, h: 4 } : { kind: "tall", h: 5, w: 6, d: 7 };
  const side = n > 0 ? "w" : "h";
  s[side] += 10;
  return s[side] * 100 + s.w * 10 + s.h;
}

export function classes(n: i64): string {
  const c = new Counter();
  const k = n > 0 ? "hits" : "misses";
  const a = c.add(k) + c.add("hits");
  c[k] = 9;
  return `${a} ${c[k]} ${c[n > 0 ? "both" : "hits"]} ${c["name"]}`;
}

export function prices(n: i64): string {
  const p: Price = { net: decimal("1.10"), gross: decimal("1.32") };
  const k = n > 0 ? "net" : "gross";
  p[k] = p[k].add(decimal("0.05"));
  return `${p[k]} ${p.net} ${p.gross}`;
}

export function calls(n: i64): i64 {
  const on = { twice: (x: i64) => x * 2, next: (x: i64) => x + 1 };
  const k = n > 0 ? "twice" : "next";
  const f = on[k];
  return f(n % 1000) + on[k](5);
}

function pluck(rows: readonly Row[], key: "id" | "name"): string {
  return rows.map((r) => r[key]).join("-");
}

export function plucked(n: i64): string {
  const rows = [row(n), row(1)];
  const p: Point = { x: 1, y: 2, z: n % 7 };
  const axis = AXES[(n % 3 + 3) % 3] ?? "x";
  later(() => p[axis] + 1);
  return `${pluck(rows, "id")} ${pluck(rows, "name")}`;
}

export function once(n: i64): string {
  const p: Point = { x: 1, y: 2, z: 3 };
  let asked = 0;
  const key = (): "x" | "y" => {
    asked += 1;
    return asked % 2 === 1 ? "x" : "y";
  };
  p[key()] += n % 9;
  p[key()] = asked;
  return `${p.x} ${p.y} ${asked}`;
}
