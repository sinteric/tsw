function mix(n: i64) {
  if (n > 2) return "big";
  if (n > 1) return n;
  return null;
}

export function joined(n: i64): string {
  const v = n > 1 ? "a" : n;
  const w = n > 1 ? 2.5 : "x";
  const q: i64 | null = n > 1 ? null : n;
  const xs = ["a", 1, true, n];
  let out = `${v} ${w} ${q ?? "none"} ${mix(n) ?? "-"}`;
  for (const x of xs) out += typeof x === "string" ? x : typeof x === "number" ? x.toString() : "b";
  return out;
}

export function mapped(n: i64): string {
  const m = ["x", 1, 2].map((x) => (typeof x === "string" ? n : x));
  const t = [1, 2, 3].map((x) => (x > n ? x : `${x}!`));
  return m.join() + t.join("/");
}

export function assigned(n: i64): string {
  let v: string | number | null = null;
  for (let i = 0; i < n; i++) {
    if (v === null) v = i;
    else if (typeof v === "number") v = `s${v}`;
    else v = null;
  }
  return `${v ?? "null"}`;
}

interface Opts {
  width?: number | string;
  onDone?: (() => string) | string;
}

export function fields(n: i64): string {
  const all: Opts[] = [
    {},
    { width: 3 },
    { width: "50%" },
    { onDone: () => `n${n}` },
    { width: 1.5, onDone: "x" },
  ];
  let out = "";
  for (const o of all) {
    const w = o.width ?? "auto";
    out += typeof w === "number" ? `${w}px` : w;
    if (o.onDone != null) out += typeof o.onDone === "function" ? o.onDone() : o.onDone;
    if (o.width === 3) out += "THREE";
    if (typeof o.width === "undefined") out += "?";
    out += ",";
  }
  return out;
}

export function taken(n: i64): string {
  const { id, name = "?" }: { id: string | i64; name?: string } = { id: n };
  const pair: [string | i64, i64] = ["a", n];
  const [p, k] = pair;
  return `${id}${name}${p}${k}`;
}

export function sorted(n: i64): string {
  const both: (string | i64)[] = [3, "b", 1, "a"];
  both.sort((a, b) =>
    typeof a === "number" && typeof b === "number" ? a - b : `${a}` < `${b}` ? -1 : 1,
  );
  const [first] = both;
  const only = both.filter((x) => x !== 3 && x !== "b");
  const found = both.find((x) => typeof x === "string");
  return (
    both.join() +
    `${first ?? "q"}` +
    only.join() +
    `${found ?? "none"}` +
    both.indexOf("a").toString()
  );
}
