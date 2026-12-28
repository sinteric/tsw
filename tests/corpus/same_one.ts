declare function loadNum(n: i64): Promise<i64>;
type Row = { id: i64; name: string };
type Listener = (n: i64) => void;
type Shape = { kind: "dot"; x: i64 } | { kind: "line"; a: i64; b: i64 };

const A: Row = { id: 1, name: "a" };
const B: Row = { id: 2, name: "b" };
const TABLE: readonly Row[] = [A, B, A];
const SEEN: ReadonlySet<Row> = new Set([A]);
const NAMES: ReadonlyMap<Row, string> = new Map([[A, "first"], [B, "second"]]);

function hear(n: i64): void {}
function other(n: i64): void {}

export function objects(): string {
  const a: Row = { id: 1, name: "x" };
  const b: Row = { id: 1, name: "x" };
  const c = a;
  return `${a === b} ${a === c} ${a !== b} ${a !== c}`;
}
export function lists(): string {
  const a = [1, 2];
  const b = [1, 2];
  const c = a;
  return `${a === b} ${a === c}`;
}
export function functions(): string {
  const f = (n: i64): void => {};
  const g = (n: i64): void => {};
  const h: Listener = hear;
  const k: Listener = hear;
  const o: Listener = other;
  return `${f === g} ${f === f} ${h === k} ${h === o} ${h === hear} ${f === h}`;
}
export function nullable(which: i64): string {
  const a: Row = { id: 1, name: "x" };
  const b: Row | null = which === 0 ? null : which === 1 ? a : { id: 1, name: "x" };
  const c: Row | null = which === 0 ? null : a;
  return `${b === a} ${b === c} ${b !== c}`;
}
export function unions(): string {
  const d: Shape = { kind: "dot", x: 1 };
  const l: Shape = { kind: "line", a: 1, b: 2 };
  const all: Shape[] = [d, l];
  const e: Row = { id: 1, name: "a" };
  const m: string | Row = e;
  return `${all[0] === d} ${all[1] === d} ${all.indexOf(l)} ${all.includes(d)} ${m === e} ${m === A} ${m !== B}`;
}
export function constants(): string {
  return `${TABLE[0] === A} ${TABLE[1] === A} ${TABLE[2] === TABLE[0]} ${SEEN.has(A)} ${SEEN.has(B)} ${NAMES.get(A) ?? "none"} ${NAMES.get(B) ?? "none"} ${TABLE.indexOf(B)} ${TABLE.lastIndexOf(A)}`;
}
export function sets(): string {
  const s = new Set<Row>();
  const rows: Row[] = [];
  for (let i = 0; i < 40; i++) {
    const r: Row = { id: i, name: "r" };
    rows.push(r);
    s.add(r);
    s.add(r);
  }
  let n = 0;
  for (const r of rows) if (s.has(r)) n += 1;
  const like: Row = { id: 3, name: "r" };
  s.delete(rows[7]!);
  return `${s.size} ${n} ${s.has(like)} ${s.has(rows[7]!)} ${s.has(rows[8]!)}`;
}
export function maps(): string {
  const m = new Map<Listener, i64>();
  m.set(hear, 1);
  m.set(other, 2);
  m.set(hear, 3);
  const f: Listener = (n) => {};
  m.set(f, 4);
  return `${m.size} ${m.get(hear) ?? 0} ${m.get(other) ?? 0} ${m.get(f) ?? 0}`;
}
export function wrapped(): string {
  const wide = (n: i64 | string): void => {};
  const narrow: Listener = wide;
  const again: Listener = wide;
  const fewer = (): void => {};
  const passed: Listener = fewer;
  const s = new Set<Listener>([narrow, passed]);
  return `${narrow === again} ${s.has(again)} ${s.has(fewer)} ${passed === narrow}`;
}
type Bus = { on: (f: Listener) => () => boolean; fire: (n: i64) => i64; size: () => i64 };
function makeBus(): Bus {
  const all = new Set<Listener>();
  return {
    on: (f) => {
      all.add(f);
      return () => all.delete(f);
    },
    fire: (n) => {
      let c = 0;
      for (const f of all) {
        f(n);
        c += 1;
      }
      return c;
    },
    size: () => all.size,
  };
}
export function bus(): string {
  const b = makeBus();
  let sum = 0;
  const f = (n: i64): void => {
    sum += n;
  };
  const off = b.on(f);
  b.on(f);
  const g: Listener = (n) => {
    sum += 10 * n;
  };
  const offG = b.on(g);
  const a = b.fire(1);
  const gone = off();
  const again = off();
  const c = b.fire(2);
  return `${a} ${gone} ${again} ${c} ${sum} ${b.size()} ${offG()} ${b.size()}`;
}
export function loops(): string {
  const s = new Set<Listener>();
  const kept = (n: i64): void => {};
  for (let i = 0; i < 3; i++) {
    const own = (n: i64): void => {};
    s.add(kept);
    s.add(own);
    s.add(own);
  }
  function named(n: i64): void {}
  for (const k of [1, 2, 3]) s.add(named);
  [1, 2, 3].forEach(() => { s.add(named); });
  return `${s.size} ${s.has(kept)} ${s.has(named)}`;
}
export function widened(): string {
  const f = (n: i64 | string): void => {};
  const list: Listener[] = [f, f];
  const texts: ((s: string) => void)[] = [f];
  const both: (n: i64 | string) => void = f;
  return `${list[0] === list[1]} ${list.indexOf(f)} ${both === f} ${texts.includes(f)}`;
}
function makes(): Listener {
  const f = (n: i64): void => {};
  return f;
}
export function madeApart(): string {
  const a = makes();
  const b = makes();
  return `${a === b} ${a === a} ${[a, b].indexOf(b)}`;
}
type Handler = (x: i64) => i64;
type Op = { name: string; run: Handler };
function twice(x: i64): i64 { return x * 2; }
const same: Handler = (x) => x;
const OPS: readonly Op[] = [{ name: "twice", run: twice }, { name: "same", run: same }, { name: "twice again", run: twice }];
const BY: ReadonlyMap<Handler, string> = new Map([[twice, "t"], [same, "s"]]);
export function constFns(): string {
  const t: Handler = twice;
  return `${OPS[0]!.run === twice} ${OPS[0]!.run === OPS[2]!.run} ${OPS[1]!.run === same} ${OPS[1]!.run === twice} ${BY.get(twice) ?? "-"} ${BY.get(same) ?? "-"} ${BY.get(OPS[2]!.run) ?? "-"} ${t === OPS[0]!.run}`;
}
export function empties(): string {
  const a = {};
  const b = {};
  const xs: i64[] = [];
  const ys: i64[] = [];
  return `${a === b} ${a === a} ${xs === ys} ${xs === xs}`;
}
class Chain { next: Chain | null = null; constructor(readonly v: i64) {} }
export function classes(): string {
  const a = new Chain(1);
  const b = new Chain(1);
  a.next = b;
  b.next = a;
  let n = 0;
  let at: Chain | null = a;
  const seen = new Set<Chain>();
  while (at && !seen.has(at)) { seen.add(at); at = at.next; n += 1; }
  return `${n} ${at === a} ${a.next === b} ${a.next.next === a} ${a === b}`;
}
type Tree = { v: i64; kids: Tree[] };
export function trees(): string {
  const leaf: Tree = { v: 1, kids: [] };
  const root: Tree = { v: 0, kids: [leaf, leaf, { v: 1, kids: [] }] };
  const rest = root.kids.filter((k) => k !== leaf);
  const moved = root.kids === root.kids;
  const m = new Map<Tree, Tree>([[leaf, root]]);
  const pairs = [...m].map(([k, v]) => k === leaf && v === root);
  return `${rest.length} ${moved} ${m.get(leaf) === root} ${pairs.join(",")} ${root.kids.lastIndexOf(leaf)}`;
}
const NONE: Row = { id: 0, name: "none" };
export function readonlyInSet(): boolean {
  const s = new Set<Row>();
  return s.has(NONE) || s.delete(TABLE[0]!);
}
export function readonlyInMap(): i64 {
  const s = new Map<Row, i64>();
  return s.get(NONE) ?? 3;
}
export function readonlyInList(): i64 {
  const s: Row[] = [{ id: 0, name: "none" }];
  return s.indexOf(NONE) + s.lastIndexOf(NONE) + (s.includes(NONE) ? 1 : 0);
}
export function readonlyBeside(): boolean {
  const s: Row = { id: 0, name: "none" };
  return s === NONE;
}
function heldList(xs: readonly i64[]): boolean {
  const s = new Set<i64[]>();
  s.add([1]);
  return s.has(xs);
}
type Item = Row | null;
function items(i: Item, xs: Item[]): string {
  const s = new Set<Item>(xs);
  s.add(null);
  const t = new Set<string | Row>(["a"]);
  if (i) t.add(i);
  return `${s.size} ${s.has(i)} ${s.has(null)} ${t.has("a")} ${t.size}`;
}
export function readonlyList(): string {
  const xs: i64[] = [1];
  const s = new Set<i64[]>([xs]);
  const view: readonly i64[] = xs;
  return `${heldList(view)} ${s.has(view)} ${s.delete(view)} ${s.size}`;
}
export function mixedItems(): string {
  const r: Row = { id: 1, name: "a" };
  return `${items(r, [r, null, r])} ${items(null, [r])}`;
}
export async function afterWaits(n: i64): Promise<string> {
  const rows: Row[] = [];
  for (let i = 0; i < 12; i++) rows.push({ id: i, name: "r" });
  const all = new Set(rows);
  const f = (k: i64): void => {};
  const fns = new Map<Listener, i64>([[f, 1], [hear, 2]]);
  const got = await loadNum(n);
  const there = rows.filter((r) => all.has(r)).length;
  const again = await loadNum(n + 1);
  all.delete(rows[3]!);
  return `${got <= again} ${there} ${all.has(rows[3]!)} ${all.has(rows[4]!)} ${fns.get(f) ?? 0} ${fns.get(hear) ?? 0} ${fns.get(other) ?? 0}`;
}
