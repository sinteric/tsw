declare function getNum(id: i64): i64;
declare function loadNum(id: i64): Promise<i64>;

type Row = { name: string; note: string };

export function joined(n: i64): string {
  let out = "";
  for (let i = 0; i < n % 40; i += 1) out += `${i},`;
  return out;
}

export function keptOnTheWay(n: i64): string {
  let out = "가";
  const seen: string[] = [];
  const rows: Row[] = [];
  for (let i = 0; i < n % 12; i += 1) {
    out += `${i}`;
    if (i % 3 === 0) seen.push(out);
    out += "나";
    const row: Row = { name: out, note: "" };
    if (i % 4 === 1) rows.push(row);
    out = out + "-" + `${i * 2}`;
  }
  return `${out}|${seen.join("/")}|${rows.map((r) => r.name).join("/")}|${out.length}`;
}

export function twoAtOnce(n: i64): string {
  let left = "";
  let right = "";
  for (let i = 0; i < n % 30; i += 1) {
    left += i % 2 === 0 ? "a" : "";
    right += left;
    if (i % 5 === 4) left = right;
    if (i % 7 === 6) right = "";
  }
  return `${left}:${right}`;
}

export function withItself(n: i64): string {
  let out = "ab";
  for (let i = 0; i < n % 6; i += 1) {
    out += out;
    out += out.slice(0, 1) + "c";
  }
  return out;
}

export function lines(n: i64): string {
  const all: string[] = [];
  for (let i = 0; i < n % 8; i += 1) {
    let line = "";
    for (let j = 0; j <= i; j += 1) {
      if (line.length > 0) line += " ";
      if (line !== "") line += "+";
      line += `${j}`;
      if (line === "0 +1") all.push(line);
    }
    all.push(line);
  }
  return all.join("\n");
}

export function byCallback(n: i64): string {
  let out = ">";
  const add = (s: string): void => {
    out += s;
  };
  Array.from({ length: n % 9 }, (_, i) => i).forEach((i) => {
    out += `${i}`;
    add(out.length > 5 ? "." : "");
  });
  const before = out;
  for (let i = 0; i < 4; i += 1) add("!");
  return `${before} ${out}`;
}

function wrapped(s: string, n: i64): string {
  const first = s;
  for (let i = 0; i < n; i += 1) {
    s += "é";
    if (s.length > 6) return `${first}<${s}`;
  }
  return s;
}

export function parameter(n: i64): string {
  const s = "x".repeat(n % 5);
  return `${wrapped(s, n % 9)} ${s}`;
}

export function whenThrown(n: i64): string {
  let out = "";
  const seen = new Map<string, i64>();
  for (let i = 0; i < 10; i += 1) {
    try {
      out += "a";
      seen.set(out, i);
      out += word(i, n % 7);
      out += "b";
    } catch (e) {
      out += "!";
    } finally {
      out += ";";
    }
  }
  return `${out} ${[...seen.keys()].join(",")}`;
}

function word(i: i64, bad: i64): string {
  if (i % 7 === bad) throw new Error("no");
  return `${i}`;
}

export function insideAnother(n: i64): string {
  let out = "";
  const seen: string[] = [];
  for (let i = 0; i < n % 10; i += 1) {
    const same = out === (out += "x");
    seen.push(same ? "same" : (out += "y"));
  }
  return `${out} ${seen.join(",")}`;
}

export function fromHost(n: i64): string {
  let out = "";
  for (let i = 0; i < n % 5; i += 1) out += `${getNum(i)} `;
  return out;
}

export async function aroundWaits(n: i64): Promise<string> {
  let out = "";
  const seen: string[] = [];
  for (let i = 0; i < n % 6; i += 1) {
    out += "a";
    out += "b";
    const x = await loadNum(i);
    out += `${x}`;
    if (i % 2 === 0) seen.push(out);
    out += `${await loadNum(i + 1)}`;
    out += "c";
  }
  return `${out} ${seen.join(",")}`;
}

function* grownWords(n: i64): Generator<string> {
  let out = "";
  for (let i = 0; i < n; i += 1) {
    out += `${i}`;
    yield out;
    out += "-";
  }
}

export function fromGenerator(n: i64): string {
  return [...grownWords(n % 9)].join(" ");
}

export function emptyParts(n: i64): string {
  const start = `s${n % 3}`;
  let out = start;
  for (let i = 0; i < n % 7; i += 1) {
    out += "";
    if (i > 2) out += "z";
  }
  return `${start} ${out}`;
}

export function readOnTheWay(n: i64): string {
  let out = "";
  let found = 0;
  for (let i = 0; i < n % 9; i += 1) {
    if (!out.endsWith(",")) out += ",";
    if (out.includes(`${i}`)) found += 1;
    out += `${i}`;
    found += out.indexOf((out += ";"));
    if (out.startsWith(out)) out += out.at(-1) ?? "none";
    if (out) out += " ";
  }
  return `${out} ${found}`;
}
