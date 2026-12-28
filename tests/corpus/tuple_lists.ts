type Rgb = [number, number, number];
const BASE: Rgb = [0.5, 1, 2];
const MIX = [1, 2.5, "x"] as const;
function pair(k: i64): [i64, number] {
  return [k, 2.5];
}
export function uses(k: i64): string {
  const c: Rgb = [k, 2, 3.5];
  let out = "";
  for (const x of c) out += `${x},`;
  for (const [i, x] of [...c].entries()) {
    out += `${i}${x},`;
  }
  out += `${c.map((x) => x * 2).join()} ${c.filter((x) => x > 2).length} ${c.reduce((a, b) => a + b, 0)}`;
  out += ` ${[...c, ...BASE, 9].join()} ${Math.max(...c)} ${c.includes(2)} ${c.indexOf(3.5)} ${c.at(-1) ?? 0} ${c.slice(1).join()}`;
  out += ` ${c[k] ?? -1} ${c[k + 1]!} ${BASE[k]!} ${pair(k)
    .map((x) => x / 2)
    .join()} ${pair(k)[k] ?? "none"}`;
  out += ` ${MIX.map((x) => `${x}`).join()} ${c.some((x) => x === 2)} ${c.every((x) => x > 0)} ${c.find((x) => x > 2) ?? 0} ${c.toSorted((a, b) => b - a).join()}`;
  out += ` ${c.join("|")} ${new Set(c).size} ${Array.from(c).length} ${Array.from([...c], (x) => x + 1).join()} ${c.concat([1]).join()} ${c.length}`;
  return out;
}

export function kinds(k: i64): string {
  const p: [string, i64, string | null] = ["a", k, null];
  let out = "";
  for (const x of p) out += typeof x === "string" ? x : x === null ? "nil" : `${x + 1}`;
  const at = p[k];
  out += typeof at === "number" ? `${at + 1}` : (at ?? "none");
  return out + p.map((x) => (typeof x === "number" ? x : 0)).join();
}

type Op = ["add" | "sub", i64 | null];
function part(from: Rgb, to: Rgb, t: number): Rgb {
  return from.map((x, i) => x + (to[i]! - x) * t) as Rgb;
}
function parse(line: string): [string, string] {
  return [...line.split("=")] as [string, string];
}
export function rests(k: i64): string {
  const [a, ...rest] = part([1, 2, 3], [k, 5.5, 6], 0.5);
  const two = [k, 4].map((x) => x + 1) as [i64, i64];
  two[0] += 1;
  const xs = [k, 9];
  const c = [...xs] as [i64, i64];
  xs[0] = 100;
  let b: i64;
  let more: [i64];
  [b, ...more] = two;
  return `${a} ${rest.join()} ${rest[1]} ${two.join()} ${c.join()} ${b} ${more[0]}`;
}
export function split(k: i64): string {
  return parse(k === 0 ? "a=b" : k === 1 ? "a" : "a=b=c").join(" is ");
}

type Level = "low" | "high";
export function literals(k: i64): string {
  const pair: ["low", Level] = ["low", k > 0 ? "high" : "low"];
  const all: Level[] = [...pair];
  const read: readonly Level[] = [...pair];
  let out = "";
  for (const level of pair) out += level === "high" ? "H" : "L";
  return `${out} ${all.length} ${read.join()} ${pair.indexOf("high")}`;
}

type Dot = { x: i64; y: number };
export function objects(k: i64): string {
  const line: [Dot, Dot] = [
    { x: k, y: 0.5 },
    { x: 2, y: 1 },
  ];
  for (const dot of line) dot.x += 1;
  line.forEach((dot, i) => {
    dot.y += i;
  });
  const [first, ...others] = line;
  first.x *= 2;
  others[0].y = 9;
  const swapped = line.concat([]).reverse() as [Dot, Dot];
  return `${line.map((d) => `${d.x}:${d.y}`).join()} ${swapped[0].x} ${swapped[0] === line[1]}`;
}

export function changes(k: i64): string {
  const t: [i64, i64, i64] = [k, 2, 3];
  let out = "";
  for (const x of t) {
    t[2] = 10;
    out += `${x},`;
  }
  return `${out} ${t
    .map((x) => {
      t[1] = 7;
      return x;
    })
    .join()} ${t.join()}`;
}

function raise(t: [i64, i64, i64], by: i64): i64 {
  t[2] += by;
  return t[2];
}

export function changedWithin(k: i64): string {
  const t: [i64, i64, i64] = [k, 2, 3];
  const filtered = t.filter((x, i) => {
    t[2] = x + i;
    return true;
  });
  const found = t.find((x) => raise(t, x) > 6);
  const sum = t.reduce((a, x) => a + x + raise(t, 1));
  const all = t.every((x) => x < raise(t, -1));
  let seen = "";
  t.forEach((x, i) => {
    seen += `${i}${x} `;
    if (i === 0) [t[1], t[2]] = [t[2], t[1]];
  });
  let other: [i64, i64, i64] = [1, 2, 3];
  for (const x of other) {
    seen += `${x}`;
    other[2] += 1;
    other = [7, 8, 9];
  }
  return `${filtered.join()} ${found ?? -1} ${sum} ${all} ${seen}`;
}

export function argumentsFirst(k: i64): string {
  let t: [i64, i64, i64] = [k, 2, 3];
  const has = t.includes(raise(t, 4));
  const at = t.indexOf(raise(t, 1), raise(t, -8) - k);
  const more = t.concat([raise(t, 2)], [...t]);
  const part = t.slice(raise(t, -1) - raise(t, 0));
  const same = t.includes((t = [5, 6, 7])[1]);
  return `${has} ${at} ${more.join()} ${part.join()} ${same} ${t.join(t.length > 2 ? "+" : "-")}`;
}
