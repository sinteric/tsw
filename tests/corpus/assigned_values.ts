type Node = { value: i64; next: Node | null };
class Tokens {
  private pos: i64 = 0;
  #seen = 0;
  tokens: string[];
  constructor(tokens: string[]) {
    this.tokens = tokens;
  }
  next(): string | null {
    return this.tokens[this.pos++] ?? null;
  }
  back(): i64 {
    return --this.pos;
  }
  seen(): i64 {
    return this.#seen++;
  }
  get at(): i64 {
    return this.pos;
  }
  set at(p: i64) {
    this.pos = p;
  }
}
export function matches(n: i64): string {
  const text = "a1 b22 c333";
  const pattern = /[a-z](\d+)/;
  let m: RegExpExecArray | null;
  let out = "";
  let rest = text;
  while ((m = pattern.exec(rest)) !== null) {
    out += (m[1] ?? "") + ";";
    rest = rest.slice(m.index + m[0].length);
  }
  return out;
}
export function list(n: i64): i64 {
  let head: Node | null = null;
  for (let i = 0; i < 5; i++) head = { value: i, next: head };
  let at = head;
  let sum = 0;
  let cur: Node | null = at;
  while (cur) {
    sum = sum * 10 + cur.value;
    cur = cur.next;
  }
  let c2: Node | null = at;
  let c3: Node | null;
  while ((c3 = c2)) {
    sum += c3.value;
    c2 = c3.next;
  }
  return sum;
}
export function toks(n: i64): string {
  const t = new Tokens(["a", "b", "c"]);
  let out = "";
  let w: string | null;
  while ((w = t.next()) !== null) out += w;
  out += `${t.back()} ${t.seen()} ${t.seen()} ${(t.at = 1)} ${t.at++} ${++t.at} ${(t.at += 4)}`;
  return out;
}
export function orders(n: i64): string {
  let i = 0;
  const xs = [10, 20, 30, 40];
  const a = xs[i++]! + xs[i++]! * i + (i = 7) - i--;
  let j = 1;
  xs[j++] = j;
  xs[(j = 0)] = (j = 3) + j;
  const b = (xs[j] += 5) + xs[j]--;
  const c = [i, i++, ++i, (i *= 2), i];
  let x = 5;
  x += (x = 2) + x;
  return `${a} ${b} ${c.join(",")} ${xs.join(",")} ${x}`;
}
export function groups(n: i64): string {
  const by: Record<string, string[]> = {};
  const m = new Map<string, i64>();
  for (const w of ["ab", "ac", "b", "bc", "c"]) {
    (by[w.slice(0, 1)] ??= []).push(w);
  }
  const p: { note?: string; n: i64 | null } = { n: null };
  const note = (p.note ??= "hi") + (p.note ||= "no") + (p.note &&= "yes");
  const k = (p.n ??= n) + (p.n = 100);
  return (
    Object.entries(by)
      .map(([k, v]) => `${k}:${v.join("|")}`)
      .join(" ") +
    note +
    `${k}`
  );
}
export function chain(n: i64): number {
  let a = 0,
    b = 0;
  a = (b = n + 1);
  let total = 0;
  total += (b = 2) / 4;
  const next = () => total++;
  next();
  const r = next();
  return a + b + r + total;
}
