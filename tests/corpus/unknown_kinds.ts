class Cat { name: string; constructor(name: string) { this.name = name; } }
class Dog { constructor(readonly age: i64) {} }

function kind(x: unknown): string {
  if (x === null) {
    return "null";
  }
  if (typeof x === "string") {
    return "text " + x;
  }
  if (typeof x === "number") {
    return "number " + String(x + 0.5);
  }
  if (typeof x === "boolean") {
    return x ? "yes" : "no";
  }
  if (Array.isArray(x)) {
    return "list of " + String(x.length) + ": " + x.map((y) => kind(y)).join(",");
  }
  if (x instanceof Cat) {
    return "cat " + x.name;
  }
  if (x instanceof Dog) {
    return "dog " + String(x.age);
  }
  if (x instanceof Error) {
    return "error " + x.message;
  }
  const o = x as Readonly<Record<string, unknown>>;
  return "{" + Object.entries(o).map(([k, v]) => k + "=" + kind(v)).join(";") + "}";
}

export function everyKind(n: i64): string {
  const all: unknown[] = ["a", 1, n, true, null, [1, "b", [n]], { a: 1, b: { c: "x" } }, new Cat("tom"), new Dog(n)];
  try {
    throw new Error("no");
  } catch (e) {
    all.push(e);
  }
  return all.map((x) => kind(x)).join(" | ");
}

export function textOrNumber(n: i64): string {
  const x: unknown = n > 1 ? "red" : n;
  if (x === "red") {
    return x;
  }
  const y = x as number;
  return String(y);
}

type Theme = "light" | "dark";
function isTheme(x: unknown): x is Theme {
  return x === "light" || x === "dark";
}
export function themeGuard(a: string, b: string): string {
  const x: unknown = a + b;
  if (isTheme(x)) {
    return "theme " + x;
  }
  return "other";
}

type Rec = Readonly<Record<string, unknown>>;
const isRecord = (value: unknown): value is Rec =>
  typeof value === "object" && value !== null && !Array.isArray(value);
const isList = (value: unknown): value is readonly unknown[] => Array.isArray(value);
const isDay = (value: unknown): value is Temporal.PlainDate => value instanceof Temporal.PlainDate;
export function ownGuards(n: i64): string {
  const all: unknown[] = [{ a: n }, [n], null, "x"];
  let out = "";
  for (const x of all) {
    if (isRecord(x)) { out += String(x["a"]); } else if (isList(x)) { out += `${x.length}`; } else if (!isDay(x)) { out += String(x); }
  }
  return out + String(all.filter(isRecord).length);
}
