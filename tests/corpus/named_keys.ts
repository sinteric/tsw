type Action = "read" | "write" | "admin";
const ROLES = ["viewer", "editor", "owner"] as const;
type Role = (typeof ROLES)[number];
function isRole(s: string): s is Role { return (ROLES as readonly string[]).includes(s); }
type Op = { type: "add" | "sub"; n: i64 };
function tally(ops: Op[]): Record<"add" | "sub", i64> {
  let acc: Record<"add" | "sub", i64> = { add: 0, sub: 0 };
  for (const op of ops) acc = { ...acc, [op.type]: acc[op.type] + op.n };
  return acc;
}
export function a(n: i64): string {
  const t = tally([{ type: "add", n }, { type: "sub", n: 2 }, { type: "add", n: 4 }]);
  const all: Partial<Record<Action, boolean>> = {};
  for (const k of ["read", "write", "admin"] as const) all[k] = n > 1;

  return `${t.add} ${t.sub} ${isRole("owner")} ${isRole("x")}`;
}
type Tally = { keep: i64; add: i64; sub: i64; name: string };
export function b(n: i64): string {
  const ops: Op[] = [{ type: "add", n }, { type: "sub", n: 2 }, { type: "add", n: 4 }];
  const t = ops.reduce((acc, op) => ({ ...acc, [op.type]: acc[op.type] + 1 }), { keep: 0, add: 0, sub: 0 });
  const start: Tally = { keep: n, add: 0, sub: 0, name: "t" };
  const k = n > 2 ? "keep" : "sub";
  const u: Tally = { ...start, name: "u", [k]: 7, ["add" as const]: 9 };
  const r = Object.fromEntries((["read", "write", "admin"] as const).map((k, i) => [k, `${k}${i}`] as const)) as Record<Action, string>;
  return `${t.keep} ${t.add} ${t.sub} ${u.keep} ${u.sub} ${u.add} ${u.name} ${start.sub} ${r.read} ${r.admin} ${Object.keys(r).join()}`;
}
type Cell = string | null;
export function d(n: i64): string {
  let x: Cell | null = null;
  if (n > 0) x = "a";
  return x ?? "none";
}
