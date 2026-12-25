type A = { t: "a"; x: i64; y: string; common: i64 };
type B = { t: "b"; y: string; z: f64 | null; common: i64; w: i64 };
type C = { t: "c"; common: i64; z: f64 | null };
type U = A | B | C;
type V = B | C;
type W = { common: i64 };
type Msg = { ok: true; data: { n: i64; tags: string[] } } | { ok: false; error: { code: i64; text: string } };
type Color = "red" | "blue";
type More = Color | "green";
type Node2 = { kind: "leaf"; v: i64 } | { kind: "pair"; l: Node2; r: Node2 };
type Ev<T> = { type: "set"; value: T } | { type: "clear" };
type Box<T> = { v: T; n: i64 };
function low(u: { common: i64 }): i64 { return u.common; }
function zs(v: V): f64 { return v.z ?? 0; }
function bump(w: W): void { w.common += 1; }
function sum(n: Node2): i64 { return n.kind === "leaf" ? n.v : sum(n.l) + sum(n.r); }
function apply<T>(e: Ev<T>, old: T): T { return e.type === "set" ? e.value : old; }
function unbox<T>(b: Box<T>): T { return b.v; }
function first<T>(xs: { v: T }[], or: T): T { const x = xs[0]; return x === null ? or : x.v; }
function vOnly(u: U): string {
  if (u.t === "a") return u.y + `${u.x}`;
  return `${zs(u)}`;
}
function name(c: More): string { return c === "green" ? "G" : c; }
export function f(k: i64): string {
  const us: U[] = [
    { t: "a", x: k, y: "ya", common: 1 },
    { t: "b", y: "yb", z: 1.5, common: 2, w: 9 },
    { t: "c", common: 3, z: null },
  ];
  let tot: i64 = 0;
  for (const u of us) { tot += low(u); u.common += 10; tot += u.common; }
  const w: W = { common: k };
  bump(w);
  const b: B = { t: "b", y: "q", z: null, common: 5, w: 7 };
  bump(b);
  const vs: readonly V[] = [b, { t: "c", common: 1, z: 2.5 }];
  const m: Msg = k > 2 ? { ok: true, data: { n: k, tags: ["p", "q"] } } : { ok: false, error: { code: k, text: "bad" } };
  const ms = m.ok ? m.data.tags.join("+") : m.error.text;
  const c: Color = k > 1 ? "red" : "blue";
  const tree: Node2 = { kind: "pair", l: { kind: "leaf", v: k }, r: { kind: "pair", l: { kind: "leaf", v: 2 }, r: { kind: "leaf", v: 3 } } };
  const e: Ev<string> = { type: "set", value: "new" };
  return `${us.map(vOnly).join(";")} ${tot} ${w.common} ${b.common} ${vs.map((v) => `${zs(v)}`).join("|")} ${ms} ${name(c)} ${name("green")} ${sum(tree)} ${apply(e, "old")} ${apply<i64>({ type: "clear" }, 4)} ${unbox({ v: "u", n: k })} ${first([{ v: k }], 0)}`;
}
export function kinds(k: i64): string {
  const u: U = k > 1 ? { t: "a", x: 1, y: "s", common: 0 } : { t: "c", common: 4, z: 1 };
  const t = u.t;
  if (t === "a") return "is a";
  return `t ${t} ${u.common}`;
}
