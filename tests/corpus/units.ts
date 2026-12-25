export function len(s: string): i64 {
  return s.length;
}

export function lengths(s: string): string {
  const parts = s.split(",");
  const joined = parts.join("😀");
  const t = `${s}|${s.length}|😀`;
  return [
    `${(s + s).length}`,
    `${s.slice(1).length}`,
    `${s.slice(0, 3).length}`,
    `${s.trim().length}`,
    `${parts.length}`,
    `${joined.length}`,
    `${t.length}`,
    `${s.repeat(3).length}`,
    `${s.padStart(20, "가").length}`,
    `${s.padEnd(21, "😀").length}`,
    `${s.toLowerCase().length}`,
    `${s.toUpperCase().length}`,
  ].join(" ");
}

export function sliced(s: string): string {
  const n = s.length;
  return `${s.slice(n - 2)}/${s.slice(1, n - 1)}/${s.slice(-3).length}`;
}

export function compare(s: string): string {
  const long: string = "abcdefghijklmnopqrstuvwxyz";
  const other: string = "abcdefghijklmnopqrstuvwxyZ";
  const near = s + "x";
  return [
    `${s === s.slice(0)}`,
    `${s === near}`,
    `${s < near}`,
    `${near > s}`,
    `${long === other}`,
    `${long < other}`,
    `${(s + long) === (s + long)}`,
    `${(s + long) < (s + other)}`,
    `${(long + s) === (long + s.toUpperCase())}`,
  ].join(" ");
}

export function search(s: string): string {
  const hay = "0123456789" + s + "0123456789" + s;
  return [
    `${hay.indexOf(s)}`,
    `${hay.indexOf("9" + s + "0")}`,
    `${hay.includes(s + "01234567")}`,
    `${hay.includes(s + "01234568")}`,
    `${hay.startsWith("0123456789" + s)}`,
    `${hay.endsWith("789" + s)}`,
    `${hay.indexOf("23456789x")}`,
  ].join(" ");
}

export function host(s: string): i64 {
  const t = s + s;
  return t.length + t.indexOf(s);
}
