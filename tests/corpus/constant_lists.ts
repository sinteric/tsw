const PLAN = { free: 0, pro: 12, team: 40 } as const;
const KIND = { FREE: "free", PRO: "pro" } as const;
const MIX = { a: 1, b: "x", c: true };
const PRICE = { "2": 1, a: 2, "1": 9.5, b: 3 };

interface Cfg { name: string; size: i64; note?: string; more?: string }
const CFG: Cfg = { size: 3, name: "a", note: "n" };
const FNS = { up: (s: string) => s.toUpperCase(), low: (s: string) => s.toLowerCase() };
const TABLE = { one: { w: 1, h: 2 }, two: { h: 3, w: 4 } } as const;
const BASE = { x: 1, y: 2 };
const ALL = { z: 0, ...BASE, x: 7 };
const NAMES = Object.keys(KIND);
const KINDS = Object.values(KIND);
const PRICES = Object.values(PRICE);
const NESTED = Object.entries(TABLE.one);

type Kind = (typeof KIND)[keyof typeof KIND];

function shown(k: Kind): string {
  return k === "free" ? "0" : "12";
}

export function plans(n: i64): string {
  let out = "";
  for (const p of Object.keys(PLAN)) out += `${p}=${PLAN[p] + n};`;
  for (const [k, v] of Object.entries(PLAN)) out += `${k}:${v}`;
  return out + Object.values(PLAN).map((v) => v * n).join();
}

export function kinds(): string {
  return KINDS.map(shown).join() + NAMES.join() + Object.values(KIND).map((k) => shown(k)).join();
}

export function mixed(): string {
  return Object.values(MIX).map((m) => `${typeof m}${m}`).join();
}

export function prices(): number {
  let sum = 0;
  for (const p of Object.values(PRICE)) sum = sum * 10 + p;
  for (const p of PRICES) sum = sum * 10 + p;
  for (const [k, p] of Object.entries(PRICE)) sum = sum * 10 + p + k.length;
  return sum;
}

export function order(): string {
  return `${Object.keys(PRICE).join()} ${Object.keys(ALL).join()} ${Object.values(ALL).join()} ${Object.keys(CFG).join()} ${Object.values(CFG).join()}`;
}

export function cfg(): string {
  return Object.entries(CFG).map(([k, v]) => `${k}${typeof v}${v}`).join();
}

export function fns(s: string): string {
  let out = s;
  for (const f of Object.values(FNS)) out += f(out);
  for (const [n, f] of Object.entries(FNS)) out += n + f(out);
  return out;
}

export function nested(): i64 {
  let n = 0;
  for (const t of Object.values(TABLE)) n = n * 10 + t.w * 2 + t.h;
  for (const [k, v] of NESTED) n = n * 10 + v + k.length;
  return n;
}

export function changed(): i64 {
  const xs = Object.values(BASE);
  xs.push(9);
  return xs.length + Object.values(BASE).length;
}

export function wanted(): string {
  const a: string[] = Object.keys(PLAN);
  const b: string[] = Object.values(KIND);
  const c: number[] = Object.values(PLAN);
  const d: (string | null)[] = Object.values(KIND);
  const e = new Map<string, number>(Object.entries(PLAN));
  const s = new Set(Object.values(KIND));
  a.push("q");
  c.push(1.5);
  return `${a.join()}${b.join()}${c.join()}${d.length}${e.get("pro") ?? 0}${s.has("free")}${Object.values(PLAN).includes(12)}${Object.entries(BASE).map(([k, v]) => `${k}${v}`).join()}`;
}
