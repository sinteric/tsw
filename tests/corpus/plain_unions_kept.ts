declare class Item {
  price(): i64;
}

declare function getItem(id: i64): Item;
declare function later(f: () => i64): void;
declare function laterText(f: () => string): void;
declare function loadNum(id: i64): Promise<i64>;
type Held =
  Item | string | readonly i64[] | { readonly deep: Deep } | (() => string) | boolean | null;
type Deep = ReadonlyMap<string, i64> | ReadonlySet<i64> | { readonly tag: string } | string;
type Money = decimal | string | null;
function deep(d: Deep): string {
  if (typeof d === "string") return d;
  if (d instanceof Map) return `m${d.get("a") ?? -1}`;
  if (d instanceof Set) return `s${[...d].join()}`;
  return d.tag;
}

function show(h: Held): string {
  if (h === null) return "null";
  if (typeof h === "string" || typeof h === "boolean") return `${h}`;
  if (typeof h === "function") return h();
  if (Array.isArray(h)) return h.join("+");
  if (h instanceof Item) return h.price().toString();
  return deep(h.deep);
}

function money(m: Money): string {
  return typeof m === "object" ? (m === null ? "none" : m.add(decimal("0.5")).toString()) : m;
}

function made(n: i64): Held[] {
  return [
    getItem(n),
    "text",
    [n, 2],
    { deep: "d" },
    { deep: new Map([["a", n]]) },
    { deep: new Set([n, 1]) },
    { deep: { tag: "t" } },
    () => `f${n}`,
    n > 1,
    null,
  ];
}

export function kept(n: i64): i64 {
  const all = made(n);
  const cash: Money[] = [decimal("1.25"), "x", null];
  laterText(() => all.map(show).join(" "));
  laterText(() => cash.map(money).join(" "));
  const one: Held = n > 0 ? getItem(n + 1) : "none";
  laterText(() => show(one));
  return all.length;
}

export async function heldOver(n: i64): Promise<string> {
  const all = made(n);
  const cash: Money[] = [decimal("1.25"), "x", null];
  const a = await loadNum(n);
  const b = all.map(show).join(" ");
  const c = await loadNum(a % 10);
  return b + all.map(show).join("/") + cash.map(money).join() + c.toString();
}
