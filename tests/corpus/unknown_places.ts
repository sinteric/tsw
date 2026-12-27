const DEFAULTS: Readonly<Record<string, unknown>> = { theme: "light", size: 12, on: true, none: null, deep: { list: [1, "a", { x: 2 }] }, neg: -1.5 };
const LIST: readonly unknown[] = [1, "two", null, [3], { four: 4 }, false];
const ONE: unknown = 5;
const DAY: unknown = "x";
type Mode = "a" | "b";
type Pick2 = 1 | 2 | 3;

export function constants(n: i64): string {
  let out = "";
  for (const k of Object.keys(DEFAULTS)) {
    out += k + "=" + String(DEFAULTS[k]) + ";";
  }
  for (const x of LIST) {
    out += typeof x + String(x);
  }
  if (typeof ONE === "number") {
    out += String(ONE + 1);
  }
  return out + JSON.stringify(DEFAULTS) + JSON.stringify(LIST) + String(DAY);
}

export function casts(n: i64): string {
  const x: unknown = n > 0 ? "a" : 2;
  const all: unknown[] = [];
  if (n > 0) {
    all.push(x as Mode);
    all.push(x as string | null);
  } else {
    all.push(x as Pick2);
    all.push(x as number | string);
  }
  const m = x as Mode | Pick2;
  return m === "a" ? "is a" : String(m) + String(all.length);
}

export function wrongCast(n: i64): string {
  const x: unknown = n > 0 ? "c" : 2;
  if (n > 3) {
    return x as Mode;
  }
  return x as string;
}

export function equality(n: i64): boolean {
  const x: unknown = n;
  const y: unknown = n > 2 ? "s" : null;
  return x === 2 || y === "s" || y === null;
}

export function dates(n: i64): string {
  const d = Temporal.PlainDate.from("2026-01-02").add({ days: n % 100 });
  const x: unknown = d;
  if (x instanceof Temporal.PlainDate) {
    return x.toString() + String(x);
  }
  return "no";
}

function show(x: unknown, by?: unknown): string {
  return String(x) + (by == null ? "" : String(by));
}
export function passed(n: i64): string {
  const list: string[] = ["a", "b"];
  return show(n) + show("a", 1) + show(null) + show([...list]) + show({ n }) + show(n > 1 ? n : "small") + show(n > 1 ? "a" : null);
}

export function merged(n: i64): string {
  const a: Record<string, unknown> = { ...DEFAULTS, theme: "dark" };
  a["n"] = n;
  a.more = [n];
  delete a["none"];
  const text: Record<string, string> = { x: "y" };
  const b: Record<string, unknown> = { ...a, x: text["x"] ?? "" };
  return JSON.stringify(b);
}

export function walked(n: i64): i64 {
  const count = (x: unknown): i64 => {
    if (Array.isArray(x)) {
      let sum: i64 = 0;
      for (const y of x) {
        sum += count(y);
      }
      return sum;
    }
    return x === null ? 0 : 1;
  };
  return count([1, [2, [3, null]], "a"]);
}

export function caught(n: i64): string {
  try {
    if (n > 1) {
      throw new Error("big");
    }
    const r = parseJson<unknown>("{");
    return r.ok ? "ok" : "bad";
  } catch (e) {
    if (e instanceof Error) {
      return e.message;
    }
    return "?";
  }
}
