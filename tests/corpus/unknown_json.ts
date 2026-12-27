class Cat { name: string; constructor(name: string) { this.name = name; } }
class Dog { constructor(readonly age: i64) {} toString(): string { return "Dog " + String(this.age); } }

export function asText(n: i64): string {
  const d = new Dog(n);
  const all: unknown[] = ["a", 1, n, 1.5, true, null, [1, null, "b", [n]], { a: 1, b: { c: "x" } }, new Cat("tom"), d, toDecimal(n)];
  try {
    throw new RangeError("no");
  } catch (e) {
    all.push(e);
    all.push(`${e}`);
  }
  let out = "";
  for (const x of all) {
    out += String(x) + "|" + `${x}` + ";";
  }

  return out;
}

export function anyShape(k: i64): string {
  const texts = ["1", "\"a\"", "null", "[1, 2.5, [true, null]]", "{\"a\": {\"b\": [1]}, \"c\": \"x\", \"a2\": 1e400}", "{\"a\": {\"b\": [1]}, \"c\": \"x\"}", "nope", "[1,", ""];
  const r = parseJson<unknown>(texts[idiv(k < 0 ? -(k + 1) : k, 1) % texts.length]!);
  if (!r.ok) {
    return "no " + r.error.slice(0, 4);
  }
  const value: unknown = r.value;
  if (typeof value === "object" && value !== null && !Array.isArray(value)) {
    const o = value as Readonly<Record<string, unknown>>;
    return Object.keys(o).join(",") + String(o["c"]) + JSON.stringify(value);
  }
  return String(value) + " " + JSON.stringify(value) + JSON.stringify(value, null, 2);
}

type Settings = { theme: string; more: unknown; extra?: unknown };
export function inField(k: i64): string {
  const r = parseJson<Settings>(k > 5 ? "{\"theme\": \"a\", \"more\": [1, {\"x\": null}]}" : "{\"theme\": \"a\", \"more\": null, \"extra\": 4}");
  if (!r.ok) {
    return r.error;
  }
  const v: Settings = r.value;
  const again: Settings = { theme: "b", more: { k: k, list: [k] } };
  return JSON.stringify(v) + String(v.extra ?? "none") + JSON.stringify(again);
}

export function classRefused(k: i64): string {
  const x: unknown = k > 2 ? new Cat("a") : "t";
  try {
    return JSON.stringify(x);
  } catch (e) {
    return String(e);
  }
}
