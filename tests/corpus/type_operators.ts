const THEMES = ["light", "dark"] as const;
type Theme = (typeof THEMES)[number];
type TreeNode = { kind: "leaf" | "branch"; same: TreeNode["kind"]; label: string; size?: i64 };
interface Mail {
  id: i64;
  subject: string;
  read: boolean;
  note?: string;
}
type Patch = Partial<Mail>;
type Full = Required<Mail>;
type Head = Pick<Mail, "id" | "subject">;
type Rest = Omit<Mail, "id" | "note">;
type Errors = Partial<Record<keyof Mail, string>>;
type Shape =
  | { kind: "circle"; r: number }
  | { kind: "square"; side: number }
  | { kind: "dot" };
type Round = Extract<Shape, { kind: "circle" }>;
type Flat = Exclude<Shape, { kind: "circle" }>;
type ShapeKind = Shape["kind"];
type Warm = Exclude<"red" | "orange" | "blue", "blue">;
type Low = Exclude<1 | 2 | 3, 3>;
type Text = NonNullable<string | null>;

const DEFAULTS = { page: 1, size: 20, order: "asc" };
type Settings = typeof DEFAULTS;
const FROZEN = { a: "x", b: [1, 2] } as const;
type A = (typeof FROZEN)["a"];

function patch(m: Mail, p: Patch): Mail {
  return { ...m, ...p };
}

function area(s: Shape): number {
  return s.kind === "circle" ? s.r * s.r : s.kind === "square" ? s.side * s.side : 0;
}

function flat(s: Flat): string {
  return s.kind === "square" ? `square ${s.side}` : s.kind;
}

function check(m: Mail): Errors {
  const e: Errors = {};
  if (m.subject === "") {
    e.subject = "empty";
  }
  if (m.id < 0) {
    e.id = "below zero";
  }
  return e;
}

export function parts(n: i64): string {
  const m: Mail = { id: n, subject: "s", read: false };
  const q = patch(m, n > 1 ? { read: true, subject: "z" } : { note: "kept" });
  const h: Head = q;
  const r: Rest = { subject: "a", read: false };
  r.read = n > 0;
  const full: Full = { id: 1, subject: "", read: true, note: "n" };
  return `${q.read} ${q.note ?? "-"} ${h.id} ${h.subject} ${r.subject} ${r.read} ${full.note} ${m.subject}`;
}

export function errors(n: i64): string {
  const e = check({ id: n, subject: n % 2 === 0 ? "" : "x", read: true });
  return `${e.id ?? "-"} ${e.subject ?? "-"} ${Object.keys(e).join()}`;
}

export function shapes(n: i64): string {
  const c: Round = { kind: "circle", r: 2 };
  const k: ShapeKind = n > 0 ? "dot" : "square";
  const f: Flat = n > 3 ? { kind: "square", side: 3 } : { kind: "dot" };
  const all: Shape[] = [c, f];
  return `${area(c)} ${k} ${flat(f)} ${all.map(area).join()}`;
}

export function named(n: i64): string {
  const t: Theme = n > 2 ? "light" : "dark";
  const s: Settings = { page: n, size: 3, order: "zz" };
  s.order = "q";
  const node: TreeNode = { kind: "leaf", same: "branch", label: "l" };
  const w: typeof node.label = "hey";
  const x: A = "x";
  const warm: Warm = n > 1 ? "red" : "orange";
  const low: Low = n > 1 ? 2 : 1;
  const text: Text = `${low}`;
  return `${t} ${s.order} ${s.page + DEFAULTS.size} ${node.same} ${w} ${x} ${warm} ${text}`;
}
