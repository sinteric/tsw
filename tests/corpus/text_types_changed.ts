type Px = `${number}px` | "auto";
type YM = `${number}-${number}`;
export function changed(n: i64): string {
  let p: Px = "auto";
  let out: string = p;
  p = `${n}px`;
  out += p;
  if (n > 1) p = "auto";
  else p = "3px";
  if (p === "auto") out += "!";
  else {
    const q: `${number}px` = p;
    out += q;
  }
  while (p !== "auto") {
    p = "auto";
  }
  const last: "auto" = p;
  return out + last;
}
export function asStrings(n: i64): string {
  const p: Px = n > 2 ? "auto" : `${n}px`;
  const f = (x: Px): boolean => x !== "auto";
  const s = p.replace("px", "") + p.slice(0, 2) + p.toUpperCase();
  const y: YM = "2024-01";
  const [yy, mm] = y.split("-");
  const d = y < "2025" ? "old" : "new";
  return `${s}${f(p)}${yy!}${mm!}${d}${y + p}`;
}
function over(x: YM | null | Px): string {
  if (x === null) return "n";
  if (x === "auto") return "a";
  if (x.endsWith("px")) return "p" + x;
  return x;
}
export function overs(n: i64): string {
  return over(null) + over("auto") + over(`${n}px`) + over(`${n}-1`) + over("4px") + over("1-2");
}
export function laterSet(n: i64): string {
  const { a: q, ...rest } = { a: "1-1" as YM, b: `${n}` };
  const w: YM = q;
  let e: YM;
  if (n > 0) e = "1-1";
  else e = `${n}-0`;
  return w + rest.b + e;
}
