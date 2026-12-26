type Limits = { most?: i64; name: string | null; in: { n: i64 | null } };
type Shape = { kind: "square"; side: i64 } | { kind: "text"; text: string };

declare function loadNum(k: i64): Promise<i64>;

const TITLE: string | null = "main";
const NONE: string | null = null;
const LIMITS: Limits = { most: 5, name: null, in: { n: 3 } };
const MIXED: string | i64 = 4;
const WORD: string | i64 | null = "word";
const SHAPE: Shape = { kind: "text", text: "abc" };
const SHAPES: Shape[] = [{ kind: "square", side: 3 }, SHAPE];
const MODE: "a" | "b" | "c" = "b";
const LEVEL: 1 | 2 | 3 = 2;
const PART: 0.5 | 1.5 | null = 1.5;
const PAIR: readonly [i64 | null, string] = [7, "p"];
const LIST: i64[] | null = [1, 2, 3];
const PRICE: decimal | null = decimal("1.50");
const RATE: number | null = 0.25;
const TABLE: Record<string, i64> = { a: 1 };

class Settings {
  static readonly TOP: string | null = "top";
  static readonly LOW: string | null = null;

  static size(): i64 {
    return Settings.TOP === null ? 0 : Settings.TOP.length;
  }
}

function noted(xs: string[], x: string): void {
  xs.push(x);
}

export function nulls(n: i64): string {
  const out: string[] = [];
  if (TITLE !== null) {
    out.push(TITLE.toUpperCase());
  }
  out.push(NONE === null ? "none" : NONE.toUpperCase());
  if (LIMITS.most != null && LIMITS.in.n !== null) {
    out.push(`${LIMITS.most + LIMITS.in.n + n}`);
  }
  if (LIMITS.name === null) {
    noted(out, "unnamed");
  } else {
    noted(out, LIMITS.name.trim());
  }
  if (LIST === null || PAIR[0] === null) {
    return "";
  }
  let sum = PAIR[0];
  for (const x of LIST) {
    sum += x;
    noted(out, `${LIST.length}`);
  }
  out.push(`${sum}`, PRICE === null ? "" : PRICE.add(PRICE).toString());
  out.push(`${RATE === null ? 0 : RATE * 2}`);
  if (Settings.TOP === null) {
    return "";
  }
  out.push(`${Settings.TOP.length + Settings.size()}`);
  out.push(Settings.LOW === null ? "low" : Settings.LOW.trim());
  if (TABLE["a"] != null) {
    out.push(`${TABLE["a"] + 1}`);
  }
  return out.join();
}

export function kinds(n: i64): string {
  const out: string[] = [];
  if (typeof MIXED === "number") {
    out.push(`${MIXED + n}`);
  } else {
    out.push(MIXED.trim());
  }
  if (WORD === null) {
    return "";
  }
  switch (typeof WORD) {
    case "string":
      out.push(`${WORD.length}`);
      break;
    default:
      out.push(`${WORD + 1}`);
  }
  if (SHAPE.kind === "square") {
    out.push(`${SHAPE.side}`);
  } else {
    out.push(SHAPE.text);
  }
  if (SHAPES[0]?.kind === "square") {
    out.push(`${SHAPES[0].side * 2}`);
  }
  return out.join();
}

function late(m: "b" | "c"): string {
  return m === "b" ? "second" : "third";
}

function high(level: 2 | 3): i64 {
  return level * 10;
}

export function members(n: i64): string {
  const mode = MODE === "a" ? "first" : late(MODE);
  const level = LEVEL === 1 ? 1 : high(LEVEL);
  const part = PART === null ? 0 : PART + 1;
  return `${mode} ${level + n} ${part} ${LEVEL + 1}`;
}

export function inside(n: i64): string {
  if (TITLE === null || LIST === null) {
    return "";
  }
  const own = [1, 2].map((x) => TITLE.length * x + LIST.length);
  const shown = <T,>(x: T, left: i64): string =>
    left > 0 ? shown(x, left - 1) : `${TITLE}${x}`;
  const value: () => string = () => TITLE.slice(0, 2);
  const fns = [value, () => `${LIST.length}`];
  return `${own.join()} ${shown(n, 2)} ${shown("s", 1)} ${fns.map((f) => f()).join()}`;
}

export async function waits(n: i64): Promise<string> {
  if (TITLE === null || LIMITS.in.n === null) {
    return "";
  }
  let sum = LIMITS.in.n;
  for (let i = 0; i < 2; i++) {
    const got = await loadNum(i);
    sum += got + LIMITS.in.n;
  }
  return `${TITLE.length} ${sum + n}`;
}
