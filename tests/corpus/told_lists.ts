type Size = "s" | "m" | "l";
type YearMonth = `${number}-${number}`;

function isTexts(value: unknown): value is readonly string[] {
  return Array.isArray(value) && value.every((item) => typeof item === "string");
}
function isNumbers(value: unknown): value is readonly number[] {
  return Array.isArray(value) && value.every((item) => typeof item === "number");
}
const isSize = (value: unknown): value is Size => value === "s" || value === "m" || value === "l";
const isSizes = (value: unknown): value is readonly Size[] =>
  Array.isArray(value) && value.every(isSize);
const isGrid = (value: unknown): value is readonly (readonly number[])[] =>
  Array.isArray(value) && value.every(isNumbers);
const isMaybe = (value: unknown): value is readonly (string | null)[] | null =>
  value === null ||
  (Array.isArray(value) && value.every((x) => x === null || typeof x === "string"));

function told(v: unknown): string {
  if (isSizes(v) && v.length > 0) {
    const first: Size | null = v[0];
    return `sizes ${v.length} ${first ?? "-"} ${v.map((s) => s.toUpperCase()).join("+")}`;
  }
  if (isTexts(v)) {
    let out = "";
    for (const s of v) out += `${s.length}`;
    for (let i = 0; i < v.length; i++) out += v[i]!.slice(0, 1);
    return `texts ${out} ${v.includes("a")} ${v[99] ?? "none"}`;
  }
  if (isNumbers(v)) return `numbers ${v.reduce((a, b) => a + b, 0)}`;
  if (isGrid(v)) return `grid ${v.map((row) => row.join()).join("/")} ${v[0]?.length ?? -1}`;
  if (isMaybe(v)) return v === null ? "null" : `maybe ${v.map((x) => x ?? "?").join()}`;
  return `other ${JSON.stringify(v)}`;
}

export function read(text: string): string {
  const got = parseJson<unknown>(text);
  return got.ok ? told(got.value) : "bad";
}
export function all(): string {
  return [
    '["s","m"]',
    '["a","bc"]',
    "[1,2.5]",
    "[[1],[2,3]]",
    '["x",null]',
    "null",
    '{"a":1}',
    "[]",
    "[true]",
  ]
    .map(read)
    .join("\n");
}
export function months(n: i64): string {
  const list: unknown[] = ["2024-1", `${n}-2`];
  const months = list as unknown as readonly YearMonth[];
  const m: YearMonth | null = months[1];
  return `${m ?? ""} ${months.join()}`;
}
export function same(): string {
  const list: unknown[] = ["a"];
  const v: unknown = list;
  const out: boolean[] = [];
  if (isTexts(v)) {
    out.push(v === list, v === v);
    list.push("b");
    out.push(v.length === 2);
    const u: unknown = v;
    out.push(u === list);
  }
  return out.join();
}
export function captured(): string {
  const v: unknown = ["p", "q"];
  if (!isTexts(v)) return "";
  const f = (i: i64): string => v[i] ?? "-";
  return f(0) + f(1) + f(2);
}

export function nest(n: i64): string {
  const u: unknown = [["a"], [], ["b", `${n}`]];
  const g = u as readonly string[][];
  const h = u as readonly (readonly string[])[];
  return `${g.length} ${g[2]?.[1] ?? ""} ${h.map((x) => x.join("+")).join()} ${g[7]?.length ?? -1}`;
}
