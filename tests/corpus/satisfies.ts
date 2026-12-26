type Role = "admin" | "user" | "guest";
type Level = 1 | 2 | 3;
interface Rule {
  role: Role;
  level: Level;
  tags: string[];
  note?: string;
}
type Shape = { kind: "dot"; x: i64 } | { kind: "line"; to: i64 };

const COLORS = { red: "#f00", blue: "#00f" } satisfies Record<string, string>;
const LABELS = { admin: "Admin", user: "User", guest: "Guest" } as const satisfies Record<
  Role,
  string
>;
const RULE = { role: "admin", level: 2, tags: ["a", "b"] } satisfies Rule;
const FIXED = { role: "user", level: 3 } as const satisfies Pick<Rule, "role" | "level">;
const ALL = ["admin", "user"] satisfies Role[];
const STEPS = [1, 3] satisfies Level[];

function needs(r: "admin"): string {
  return `only ${r}`;
}
function level(l: 2 | 3): i64 {
  return l * 10;
}

export function constants(n: i64): string {
  return `${COLORS.red}${COLORS.blue}${LABELS.user}${needs(RULE.role)}${level(RULE.level)}${level(FIXED.level)}${ALL.join()}${STEPS.join()}${RULE.tags.length + n}`;
}
export function inside(n: i64): string {
  const r = { role: n > 1 ? "admin" : "user", level: 1, tags: [], note: `n${n}` } satisfies Rule;
  const dot = { kind: "dot", x: n } satisfies Shape;
  const name = "guest" satisfies Role;
  const many = [
    { kind: "dot", x: n },
    { kind: "line", to: 2 },
  ] satisfies Shape[];
  const deep = { a: { role: "user", level: 1 }, b: { role: "guest", level: 2 } } satisfies Record<
    string,
    { role: Role; level: Level }
  >;
  const half = { a: n, b: 2.5 } satisfies Record<string, number>;
  const fn = { go: (x) => x + n } satisfies { go: (x: i64) => i64 };
  return `${r.role}${r.level}${r.note}${dot.kind}${dot.x}${name}${many.length}${deep.a.role}${deep.b.level}${half.a}${half.b}${fn.go(2)}`;
}
export function plain(n: i64): i64 {
  const xs = [n, 2, 3] satisfies readonly i64[];
  xs.push(4);
  const pair = ["a", n] satisfies [string, i64];
  return xs.length + pair[1];
}

const SIZES = { small: [1, 2], big: [3] } as const satisfies Record<string, readonly number[]>;
const MENU = [
  { id: "a", on: true },
  { id: "b", on: false },
] as const satisfies readonly { id: string; on: boolean }[];

export function frozen(n: i64): string {
  return `${SIZES.small.length + n}${SIZES.big[0]}${MENU.map((m) => m.id).join()}${MENU[0].on}`;
}
export function rows(n: i64): i64 {
  const xs = [n, 2];
  const ys = xs satisfies readonly number[];
  return ys[1]! + xs.length;
}
