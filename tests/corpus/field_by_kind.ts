type Token =
  | { type: "word"; value: string; at: i64 }
  | { type: "op"; value: "AND" | "OR"; at: i64 }
  | { type: "paren" | "brace"; value: "(" | ")"; at: i64 }
  | { type: "count"; value: i64; at: i64 }
  | { type: "none"; value: string | null; at: i64 };
type Size = { unit: "px"; of: i64 } | { unit: "em"; of: f64 };
interface Line { first: Token; rest: readonly Token[] }

const COUNT: Token = { type: "count", value: 3, at: 0 };

function tokens(n: i64): Token[] {
  return [
    { type: "word", value: `w${n}`, at: 1 },
    { type: "op", value: n % 2 === 0 ? "AND" : "OR", at: 2 },
    { type: "brace", value: ")", at: 3 },
    { type: "count", value: n, at: 4 },
    { type: "none", value: null, at: 5 },
  ];
}

function shown(t: Readonly<Token>): string {
  const v = t.value;
  if (v === null) return "null";
  if (typeof v === "string") return `"${v}"`;
  return `${v + 1}`;
}

function textOf(t: Token): string {
  if (t.type === "count" || t.type === "none") return "";
  const { value, type } = t;
  return `${type}${value}${t.value.length}`;
}

function width(s: Size): number { return s.of * 2; }

export function run(n: i64): string {
  const all = tokens(n);
  const line: Line = { first: all[0]!, rest: all };
  const maybe: Token | null = n > 1 ? all[1]! : null;
  const typed = typeof line.first.value === "string" ? line.first.value.toUpperCase() : "";
  return [
    all.map(shown).join(), all.map(textOf).join(), shown(COUNT), `${line.first.value ?? "-"}`, typed,
    `${maybe?.value ?? "none"}`, `${width({ unit: "px", of: n })} ${width({ unit: "em", of: 1.5 })}`,
    line.rest.map((t) => `${t.value ?? "nil"}`).join(""),
  ].join("|");
}

export async function later(n: i64): Promise<string> {
  const t = tokens(n)[toI64(n % 3 + (n % 3 < 0 ? 3 : 0))]!;
  const k = await loadNum(n);
  return `${k}` + shown(t);
}
declare function loadNum(k: i64): Promise<i64>;
