declare class Cell<T> {
  get(): T;
  set(v: T): void;
}
declare function cell<T>(v: T): Cell<T>;

type Test = { field: string; min: i64 };
type Rule = Test | { and: Rule[] } | { or: Rule[]; note: string | null } | { not: Rule };
type Spot =
  | string
  | i64[]
  | { x: number; y: number }
  | { x: number; y: number; z: number }
  | { name: string };
type Found<T> = { value: T } | { error: string };
type Owner =
  { user: string; since: i64 } | { team: string; size: number } | { rate: f32; on: boolean };

function shown(rule: Rule): string {
  if ("and" in rule) return `(${rule.and.map(shown).join("&")})`;
  if ("or" in rule) return `(${rule.or.map(shown).join("|")}${rule.note ?? ""})`;
  if ("not" in rule) return `!${shown(rule.not)}`;
  return `${rule.field}${rule.min}`;
}

function made(n: i64): Rule {
  const one: Test = { field: "a", min: n };
  if (n % 4 === 0) return { and: [one, { or: [one, { not: one }], note: "x" }] };
  if (n % 4 === 1) return { or: [], note: null };
  return n % 4 === 2 ? { not: { not: one } } : one;
}

export function trees(n: i64): string {
  const rule = made(n);
  const c = cell(rule);
  if ("and" in rule) rule.and.push({ field: "late", min: 0 });
  const got = c.get();
  if ("and" in got) got.and.push({ field: "own", min: 1 });
  c.set({ or: [got, c.get()], note: "n" });
  return `${shown(rule)} ${shown(got)} ${shown(c.get())}`;
}

export function wide(n: i64): string {
  const all: Rule[] = [made(n)];
  const more = { and: all, name: "kept" };
  const test = { min: n, unit: "kg", field: "w" };
  const rules: Rule[] = [more, test];
  const got = cell(rules).get();
  all.push(test);
  return `${got.map(shown).join()} ${rules.map(shown).join()}`;
}

function place(s: Spot | null): string {
  if (s === null) return "-";
  if (typeof s === "string") return s;
  if (Array.isArray(s)) return s.join("+");
  if ("name" in s) return s.name;
  return "z" in s ? `${s.x}/${s.y}/${s.z}` : `${s.x}/${s.y}`;
}

export function mixed(n: i64): string {
  const x = n / 2;
  const deep = { x, y: 1.5, z: 2.5 };
  const all: (Spot | null)[] = ["t", deep, null, { x: 0.5, y: x }, { name: `n${n}` }, [n, 2]];
  const got = cell(all).get();
  const alone = cell<Spot | null>(n % 2 === 0 ? deep : null).get();
  return `${got.map(place).join(" ")} ${place(alone)}`;
}

function owner(o: Owner): string {
  if ("user" in o) return `${o.user} ${o.since}`;
  return "team" in o ? `${o.team} ${o.size}` : `${o.rate} ${o.on}`;
}

export function flat(n: i64): string {
  const all: Owner[] = [
    { user: "ann", since: n },
    { team: "red", size: n / 4 },
    { rate: toF32(0.5), on: n > 2 },
  ];
  const c = cell(all[((n % 3) + 3) % 3]!);
  const before = owner(c.get());
  c.set({ on: true, rate: toF32(1.25) });
  return `${before} ${owner(c.get())}`;
}

export function either(n: i64): string {
  const got = cell<Found<Rule>>(n > 3 ? { value: made(n) } : { error: `no ${n}` }).get();
  const by = cell(new Map([["k", { rule: made(n), all: [made(n + 1)] }]])).get();
  const first = by.get("k");
  const rest = first === null ? "" : first.all.map(shown).join() + shown(first.rule);
  return `${"error" in got ? got.error : shown(got.value)} ${rest}`;
}
