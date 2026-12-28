type YearMonth = `${number}-${number}`;
type T3 = Extract<"a-1" | "b-2" | "c", `${"a" | "b"}-${number}`>;
type T4 = Exclude<"a-1" | "b-2" | "c", `${string}-${number}`>;
interface Doc {
  month: YearMonth;
  tags: `#${string}`[];
}

export function reads(a: string): string {
  const r = parseJson<Doc>(a);
  if (!r.ok) return r.error;
  const d: Doc = r.value;
  return d.month + d.tags.join("|") + JSON.stringify(d);
}
export function read1(): string {
  return reads('{"month":"2024-1","tags":["#a","#"]}');
}
export function read2(): string {
  return reads('{"month":"2024-1","tags":["#a","b"]}');
}
export function read3(): string {
  return reads('{"month":"2024","tags":[]}');
}
const START: YearMonth = "2024-01";
const ALL: readonly YearMonth[] = [START, "2024-02"];
const MIXED: (YearMonth | "none")[] = ["none", "1-2"];
export function months(): string {
  return ALL.join(",") + MIXED.join(",");
}
export function monthsKept(n: i64): string {
  const seen = new Map<YearMonth, i64>();
  for (const m of ALL) seen.set(m, n);
  seen.set(`${n}-${n}`, 7);
  let out = "";
  for (const [k, v] of seen) out += `${k}=${v};`;
  return out + String(seen.has("2024-01"));
}
export function kinds(n: i64): string {
  const x: T3 = "a-1";
  const y: T4 = "c";
  const z = [`v${n}`, "w1"] as const;
  const first: `v${number}` = z[0];
  return x + y + first;
}
function narrow(m: YearMonth | null, k: YearMonth | "none"): string {
  if (m === null) return "-";
  if (m === "2024-01") return "J" + m;
  if (k !== "none") {
    const q: YearMonth = k;
    return q;
  }
  return k;
}
export function narrows(n: i64): string {
  return (
    narrow("2024-01", "none") +
    narrow(null, "none") +
    narrow(`${n}-1`, `${n}-2`) +
    narrow("1-1", "none")
  );
}
function months2<T extends YearMonth>(x: T): T {
  return x;
}
export function gen(n: i64): string {
  return months2("2024-03") + months2(`${n}-3`);
}
