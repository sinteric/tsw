const WORDS: string[] = [
  "",
  "a",
  "abc",
  "  padded  ",
  "\t\n x  ",
  "가나다",
  "café",
  "a😀b",
  "😀",
  "x,y,,z",
  ",",
  "　한 ",
  "ab ab ab",
  "﻿bom",
  "￿",
  "z",
];

const PLAIN: string[] = ["", "a", "abc", "  padded  ", "가나다", "café", "x,y,,z", "ab ab ab"];

const NEEDLES: string[] = ["", "a", "b", "ab", "가", "다", "😀", ",", " ", "zz"];

function mark(a: string, b: string): string {
  const lt = a < b;
  const gt = a > b;
  const le = a <= b;
  const ge = a >= b;
  return `${lt ? "<" : gt ? ">" : "="}${le === !gt && ge === !lt ? "" : "!"}`;
}

export function order(): string {
  let out = "";
  for (const a of WORDS) {
    for (const b of WORDS) {
      out += mark(a, b);
    }
    out += "|";
  }
  return out;
}

export function found(): string {
  let out = "";
  for (const w of WORDS) {
    for (const t of NEEDLES) {
      out += `${w.includes(t) ? 1 : 0}${w.startsWith(t) ? 1 : 0}${w.endsWith(t) ? 1 : 0}${w.indexOf(t)},`;
    }
  }
  return out;
}

export function sliced(n: i64): string {
  let out = "";
  for (const w of PLAIN) {
    out += `[${w.slice(n)}|${w.slice(-n)}|${w.slice(n, n + 2)}|${w.slice(-n, -1)}|${w.slice()}|${w.slice(2, 1)}]`;
  }
  return out;
}

export function slicedPair(n: i64): string {
  return "a😀b".slice(0, (n % 4) - 1);
}

export function trimmed(): string {
  let out = "";
  for (const w of WORDS) {
    out += `[${w.trim()}][${w.trimStart()}][${w.trimEnd()}]`;
  }
  return out;
}

export function parts(): string {
  let out = "";
  for (const w of WORDS) {
    const byComma = w.split(",");
    const bySpace = w.split(" ");
    const byWord = w.split("ab");
    out += `${byComma.length}:${byComma.join("/")};${bySpace.length}:${bySpace.join()};${byWord.join("+")}|`;
  }
  for (const w of PLAIN) {
    out += `${w.split("").join(".")}|`;
  }
  return out;
}

export function splitPair(n: i64): string {
  const w = n === 3 ? "a😀" : "가b";
  return w.split("").join("+");
}

export function padded(n: i64): string {
  let out = "";
  for (const w of PLAIN) {
    out += `[${w.padStart(n)}|${w.padEnd(n, "-=")}|${w.padStart(n % 7, "ab")}|${w.padEnd(n, "")}|${w.padStart(-n, "x")}]`;
  }
  return out + "x".padStart(n % 4 + 1, "가😀");
}

export function padPair(n: i64): string {
  return "x".padStart((n % 4) + 1, "😀");
}

export function repeated(n: i64): string {
  return `${"ab".repeat(n)}|${"".repeat(n * 1000000)}|${"가😀".repeat(n % 5)}|${"x".repeat(0)}`;
}

export function repeatNegative(n: i64): string {
  return "x".repeat(n - 10);
}

export function joined(n: i64): string {
  const none: string[] = [];
  const one = ["solo"];
  const many = ["a", "", "가", "😀", `${n}`];
  return `${none.join()}|${none.join("-")}|${one.join("-")}|${many.join()}|${many.join(" / ")}|${many.join("")}`;
}

export function counted(n: i64): i64 {
  const line = `${n},${n * 2},,${n * 3}`;
  const cells = line.split(",");
  let sum: i64 = 0;
  for (const c of cells) {
    sum += c.length;
  }
  return sum * 100 + line.indexOf(",,") + cells.length;
}

export function cased(): string {
  let out = "";
  for (const w of WORDS) {
    out += `[${w.toLowerCase()}|${w.toUpperCase()}]`;
  }
  return out + "ΟΔΟΣ ΣΑΣ".toLowerCase() + "ﬃ ß".toUpperCase();
}
