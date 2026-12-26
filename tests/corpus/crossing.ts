declare class Cell<T> {
  get(): T;
  set(v: T): void;
}
declare function cell<T>(v: T): Cell<T>;

type Size = "small" | "medium" | "large";
type Row = { name: string; spot: [i64, number]; tags: Set<string>; due?: Temporal.PlainDate };
type Shape =
  | { kind: "path"; points: [number, number][]; seen: Map<i64, boolean> }
  | { kind: "none" };

const NAMES: ReadonlyMap<string, i64> = new Map([["one", 1], ["two", 2]]);
const PRICES: Readonly<Record<Size, i64>> = { large: 30, small: 10, medium: 20 };

export function maps(n: i64): string {
  const m = new Map<i64, string>();
  for (let i = 0; i < n % 40; i++) {
    m.set(i * 7 - 9, `v${i}`);
  }
  m.delete(-9);
  m.delete(5);
  const c = cell(m);
  m.set(100, "after");
  const got = c.get();
  got.set(-9, "again");
  const all = [...got].map(([k, v]) => `${k}=${v}`).join(",");
  return `${all} ${c.get().size} ${got.get(12) ?? "none"} ${got.has(100)}`;
}

export function kinds(n: i64, x: number): string {
  const a = cell(new Map<number, [i64, string]>([[x, [n, "x"]], [0.5, [2, "half"]], [NaN, [3, "nan"]]])).get();
  const b = cell(new Map<string | null, boolean>([["", true], [null, false]])).get();
  const d = cell(new Map([[true, new Set(["q", `${n}`])]])).get();
  const [k, v] = a.get(NaN)!;
  return `${a.size} ${a.has(x)} ${k}${v} ${b.get(null)!} ${b.get("")!} ${[...d.get(true)!].join("+")}`;
}

export function sets(n: i64): string {
  const s = new Set<Size>(n % 2 === 0 ? ["large", "small"] : ["medium"]);
  const c = cell(s);
  s.add("medium");
  const small = cell(new Set([toU8(3), toU8(200), toU8(3)])).get();
  return `${[...c.get()].join()} ${c.get().has("medium")} ${small.size} ${small.has(200)}`;
}

export function given(n: i64): string {
  const names = cell(NAMES).get();
  const prices = cell(PRICES).get();
  return `${names.get("two")!} ${names.size} ${Object.entries(prices).map(([k, v]) => `${k}${v * n}`).join()}`;
}

export function records(n: i64): string {
  const counts: Record<string, i64> = { b: n, "7": 1, a: 2, "3": 4 };
  delete counts["a"];
  const c = cell(counts);
  counts.b = 0;
  const part: Partial<Record<Size, number>> = n % 3 === 0 ? { large: 1.5 } : { medium: 2, small: 0.25 };
  const p = cell(part).get();
  p.large = 9;
  return `${Object.keys(c.get()).join()} ${c.get()["b"] ?? -1} ${Object.entries(p).map(([k, v]) => `${k}:${v}`).join()}`;
}

export function tuples(n: i64): string {
  const c = cell<[i64, string | null, [boolean, Size]]>([n, n > 3 ? "big" : null, [n === 2, "small"]]);
  const [a, b, [d, e]] = c.get();
  const list = cell<readonly (readonly [string, i64])[]>([["x", 1], ["y", n]]).get();
  return `${a} ${b ?? "none"} ${d} ${e} ${list.map(([k, v]) => k + String(v)).join()}`;
}

export function rows(n: i64): string {
  const row: Row = { name: "가", spot: [n, 0.5], tags: new Set(["p"]) };
  if (n % 2 === 1) {
    row.due = Temporal.PlainDate.from("2026-12-26");
  }
  const c = cell<(Row | null)[]>([row, null, { ...row, tags: new Set() }]);
  row.tags.add("later");
  const got = c.get();
  return got.map((r) => (r ? `${r.name}${r.spot[0]}/${r.spot[1]}/${r.tags.size}/${r.due?.toString() ?? "never"}` : "-")).join();
}

export function shapes(n: i64): string {
  const shape: Shape =
    n % 2 === 0 ? { kind: "none" } : { kind: "path", points: [[1.5, 2], [3, toF64(n)]], seen: new Map([[n, true]]) };
  const got = cell(shape).get();
  if (got.kind === "none") {
    return "none";
  }
  return `${got.points.map(([x, y]) => `${x}:${y}`).join()} ${got.seen.has(n)}`;
}

export function dates(n: i64): string {
  const day = Temporal.PlainDate.from("1999-12-31").add({ days: n % 100000 });
  const clock = Temporal.PlainTime.from("23:59:59.999999999").add({ nanoseconds: n });
  const at = Temporal.Instant.from("1970-01-01T00:00:00Z").add({ seconds: n % 1000000000, nanoseconds: n % 1000 });
  const zoned = at.toZonedDateTimeISO("America/New_York");
  const fixed = at.toZonedDateTimeISO("-03:30");
  const both = day.toPlainDateTime(clock);
  const long = Temporal.Duration.from({ years: n % 9, hours: n % 30, milliseconds: n % 5000 });
  return [
    `${cell(day).get()} ${cell(clock).get()} ${cell(both).get()} ${cell(at).get()}`,
    `${cell(zoned).get()} ${cell(zoned).get().add({ months: 6 })} ${cell(fixed).get()}`,
    `${cell(long).get()} ${cell(long.negated()).get()} ${cell(zoned).get().equals(zoned)}`,
  ].join(" ");
}

export function dateParts(n: i64): string {
  const first = Temporal.PlainDate.from("2026-01-31");
  const due = cell(new Map([["a", first], ["b", first.add({ months: n % 12 })]])).get();
  const pair = cell<[Temporal.PlainTime | null, Temporal.Duration]>([null, first.until("2027-01-01")]).get();
  return `${due.get("b")!} ${pair[0] === null} ${pair[1]}`;
}

export async function later(n: i64): Promise<string> {
  const c = cell(new Map([[n, Temporal.PlainDate.from("2026-02-28")]]));
  const k = await askLater(n % 5);
  return `${c.get().get(n)!.add({ days: k % 3 })}`;
}
declare function askLater(k: i64): Promise<i64>;
