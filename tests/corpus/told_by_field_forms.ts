declare function laterText(f: () => string): void;
declare function loadNum(n: i64): Promise<i64>;

type Test = { field: string; min: i64 };
type Rule = Test | { and: Rule[] } | { or: Rule[] } | { not: Rule };
type Owner = { user: string; since: i64 } | { team: string; since: i64 };
type Some = { a: i64 } | { a: i64; b: string } | { a: i64; b: string; c: boolean };
type Cell = Rule | string | null;

const OWNERS: readonly Owner[] = [
  { user: "ann", since: 1 },
  { since: 2, team: "red" },
];
const BY_NAME = { ann: { user: "ann", since: 3 }, red: { team: "red", since: 4 } } satisfies Record<
  string,
  Owner
>;
const OLD = flipped({ field: "age", min: 3 });

function flipped(rule: Rule): Rule {
  if ("not" in rule) return rule.not;
  return { not: rule };
}

function shown(rule: Rule): string {
  return "and" in rule
    ? `(${rule.and.map(shown).join(" and ")})`
    : "or" in rule
      ? `(${rule.or.map(shown).join(" or ")})`
      : "not" in rule
        ? `not ${shown(rule.not)}`
        : `${rule.field}>=${rule.min}`;
}

function tests(rule: Rule): Test[] {
  if ("field" in rule) return [rule];
  if ("not" in rule) return tests(rule.not);
  const inside = "and" in rule ? rule.and : rule.or;
  return inside.flatMap(tests);
}

function raise(rule: Rule, by: i64): void {
  if ("and" in rule) for (const r of rule.and) raise(r, by);
  else if ("or" in rule) rule.or.forEach((r) => raise(r, by));
  else if ("not" in rule) raise(rule.not, by);
  else rule.min += by;
}

function name(owner: Owner): string {
  if (!("team" in owner)) return owner.user;
  owner.since++;
  return `team ${owner.team}`;
}

function isUser(owner: Owner): owner is { user: string; since: i64 } {
  return "user" in owner;
}

function which<T extends Some>(x: T): string {
  if ("c" in x) return `c${x.c}${x.b}${x.a}`;
  if ("b" in x) return `b${x.b}${x.a}`;
  return `a${x.a}`;
}

function cell(x: Cell): string {
  if (x === null) return "-";
  if (typeof x === "string") return x;
  if ("field" in x || "not" in x) return `[${shown(x)}]`;
  return shown(x);
}

function moved(owner: Owner, by: i64): Owner {
  if ("user" in owner) return { ...owner, since: owner.since + by };
  const { since, ...rest } = owner;
  return { ...rest, since: since - by };
}

function* walk(rule: Rule): Generator<Rule> {
  yield rule;
  if ("and" in rule) for (const r of rule.and) yield* walk(r);
  if ("or" in rule) for (const r of rule.or) yield* walk(r);
  if ("not" in rule) yield* walk(rule.not);
}

function rules(n: i64): Rule[] {
  const low: Test = { field: "low", min: n };
  const all: Rule[] = [low, { and: [low, { field: "b", min: 2 }] }, { or: [] }];
  all.push({ not: { or: [...all] } });
  all.push(flipped(all[3]!));
  return all;
}

export function trees(n: i64): string {
  const all = rules(n);
  raise(all[1]!, 10);
  const found = all
    .flatMap(tests)
    .map((t) => t.min)
    .join();
  return `${all.map(shown).join(" | ")} ${found} ${shown(OLD)} ${[...walk(all[3]!)].length}`;
}

export function owners(n: i64): string {
  const all: Owner[] = OWNERS.map((o) =>
    "user" in o ? { user: o.user, since: n } : { team: o.team, since: n * 2 },
  );
  const out = all.map(name).join();
  const later = all.map((o) => moved(o, 5));
  const users = later.filter(isUser).map((u) => `${u.user}${u.since}`);
  const since = [...all, ...later].map((o) => o.since + BY_NAME.ann.since).join();
  return `${out} ${since} ${users.join()} ${name({ ...BY_NAME.red })}`;
}

export function kinds(n: i64): string {
  const some: Some[] = [{ a: n }, { b: "x", a: n }, { c: n > 1, a: n, b: "y" }];
  const cells: Cell[] = [null, "s", { field: "f", min: n }, { not: { and: [] } }, { or: [] }];
  const at = new Map<string, Rule>([["k", { and: [] }]]);
  const k = at.get("k");
  return `${some.map((x) => which(x)).join()} ${cells.map(cell).join()} ${k != null && "and" in k}`;
}

export function kept(n: i64): string {
  const rule: Rule = n > 1 ? { and: [{ field: "a", min: n }] } : { field: "b", min: n };
  laterText(() => {
    const more: Test = { field: "more", min: n };
    const now: Rule =
      "and" in rule
        ? { and: [{ and: [] }, more] }
        : { or: [{ field: rule.field, min: rule.min }, more] };
    return `${shown(now)} ${"and" in now}`;
  });
  return shown(rule);
}

export async function waited(n: i64): Promise<string> {
  const rule: Rule = n % 2 === 0 ? { or: [] } : { not: { or: [] } };
  if ("or" in rule) {
    const min = await loadNum(n);
    rule.or.push({ field: "got", min });
    return shown(rule);
  }
  const other: Rule = { and: [rule, { field: "x", min: await loadNum(n + 1) }] };
  return shown(other);
}
