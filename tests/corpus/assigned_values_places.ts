type P = { x: number; y: number; name: string };
type Size = "s" | "m" | "l";
export function records(n: i64): string {
  const r: Record<string, i64> = {};
  const a = (r["a"] = 3) + (r["b"] = (r["c"] = n));
  const sizes: Record<Size, i64> = { s: 0, m: 0, l: 0 };
  let k: Size = "s";
  const b = sizes[k]++ + ++sizes["m"] + (sizes[(k = "l")] += 7) + sizes[k]--;
  const t: [i64, string] = [1, "a"];
  const c = t[0]++ + (t[0] = 9);
  const u = (t[1] += "b") + (t[1] = "c");
  const p: P = { x: 1, y: 2, name: "p" };
  const key: "x" | "y" = n > 0 ? "x" : "y";
  const d = p[key]++ + (p[key] = 7) + (p[key] *= 2);
  const m = new Map<string, i64>();
  let v: i64 | null;
  if ((v = m.get("q") ?? null) === null) m.set("q", (v = 1));
  if (r["a"] !== null) r["a"]++;
  return `${a} ${b} ${c} ${u} ${d} ${v} ${Object.entries(r)
    .map(([k, v]) => `${k}${v}`)
    .join()} ${Object.values(sizes).join()} ${t[0]}${t[1]} ${p.x} ${p.y}`;
}
export function widened(n: i64): string {
  let a = 1;
  const b = (a = 2.5) + a;
  let c = 0;
  const d = (c += 0.5);
  let e = 0;
  const half = () => (e += 0.5);
  const xs = [1, 2];
  let t = 10;
  xs.push((t = t / 4));
  xs.push(xs[0]++);
  let w = 3;
  const g: number = w++;
  const f: number = (w = 8);
  return `${a} ${b} ${c} ${d} ${half()} ${half()} ${xs.join()} ${g} ${f} ${w}`;
}
export function defaults(n: i64): string {
  let id = 0;
  const f = (a: i64, b: i64 = 2): string => `${a}/${b}`;
  const o = { id: id++, next: 4, list: [id++, id++] };
  for (let i = 0, j = 9; (j -= 2) > 0 && i++ < 3;) id += j;
  const { x = id++, y = 2 }: { x?: i64; y?: i64 } = { y: id++ };
  let z: i64;
  const all = [..."ab"].map((ch, at) => ch + `${(z = at)}` + `${z++}`);
  return [
    f(id++),
    f(1, 2),
    `${o.id}${o.next}${o.list.join()}`,
    `${id}`,
    `${x} ${y}`,
    all.join(),
  ].join(" ");
}
class Temp {
  #c = 1;
  get f(): number {
    return this.#c * 2;
  }
  set f(v: number) {
    this.#c = v / 2;
  }
  up(): number {
    return this.f++ + ++this.f + (this.f = 3) + (this.f -= 1) + this.#c--;
  }
}
export function props(n: i64): string {
  const t = new Temp();
  let q: Temp | null = null;
  const r = (q ??= t).up();
  return `${r} ${(q = null) === q} ${t.f}`;
}
export function tries(n: i64): string {
  let x = 0;
  let out = "";
  try {
    const y = (x = 5) + thrower((x = 6), n);
    out += `${y}`;
  } catch {
    out += `caught ${x++}`;
  } finally {
    out += ` ${(x += 1)}`;
  }
  return out;
}
function thrower(a: i64, n: i64): i64 {
  if (n % 2 === 0) throw new Error("even");
  return a;
}
