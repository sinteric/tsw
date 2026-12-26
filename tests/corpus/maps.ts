type Size = "small" | "large";
type Row = { id: string; n: i64; tags: string[] };
type Store = { rows: Map<string, Row>; seen: Set<string> };

function rowsOf(n: i64): Row[] {
  const out: Row[] = [];
  for (let i = 0; i < n; i++) {
    out.push({ id: `r${i % 7}`, n: i, tags: i % 2 === 0 ? ["even"] : ["odd", `t${i}`] });
  }
  return out;
}

function show<K, V>(m: ReadonlyMap<K, V>, text: (v: V) => string): string {
  const parts: string[] = [];
  for (const [k, v] of m) {
    parts.push(`${String(k)}=${text(v)}`);
  }
  return `${m.size}:${parts.join(" ")}`;
}

export function basics(n: i64): string {
  const m = new Map<string, i64>();
  m.set("a", n).set("b", 2).set("a", 3);
  const before = `${m.get("a") ?? 0} ${m.get("zz") ?? -1} ${m.has("b")} ${m.size}`;
  const gone = m.delete("a");
  const again = m.delete("a");
  m.set("a", 9);
  return `${before} ${gone} ${again} ${show(m, (v) => `${v}`)}`;
}

export function literals(n: i64): string {
  const m = new Map([["one", 1], ["two", 2], ["one", n]]);
  const s = new Set(["x", "y", "x"]);
  const t = new Set<i64>([3, 1, 3, n]);
  return `${show(m, (v) => `${v}`)} ${[...s].join("")} ${[...t].join(",")} ${s.size} ${t.size}`;
}

export function many(n: i64): string {
  const count = n < 0 ? 5 : 900 + n % 3000;
  const m = new Map<i64, i64>();
  for (let i = 0; i < count; i++) {
    m.set(i * 1024, i);
  }
  for (let i = 0; i < count; i += 3) {
    m.delete(i * 1024);
  }
  let sum = 0;
  let first = -1;
  for (const [k, v] of m) {
    if (first < 0) first = k;
    sum += k - v;
  }
  let found = 0;
  for (let i = 0; i < count; i++) {
    if (m.has(i * 1024)) found += 1;
    if (m.has(i * 1024 + 1)) found += 1000000;
  }
  return `${m.size} ${sum} ${first} ${found}`;
}

export function words(n: i64): string {
  const text = "the quick brown fox jumps over the lazy dog the end of the very long-winded sentence";
  const counts = new Map<string, i64>();
  for (let i = 0; i < n % 5 + 1; i++) {
    for (const w of text.split(" ")) {
      counts.set(w, (counts.get(w) ?? 0) + 1);
    }
  }
  return [...counts.entries()].map(([w, c]) => `${w}${c}`).join(" ");
}

export function floats(x: number): string {
  const s = new Set<number>([0, -0, x, x, 0 / 0, 0 / 0, 1.5]);
  const m = new Map<number, string>([[-0, "zero"], [0 / 0, "nan"]]);
  const zero = 1 / ([...m.keys()][0] ?? 1);
  return `${s.size} ${s.has(0)} ${s.has(0 / 0)} ${m.get(0) ?? "?"} ${m.get(0 / 0) ?? "?"} ${zero}`;
}

export function kinds(n: i64): string {
  const sizes = new Map<Size, i64>([["small", 1], ["large", n]]);
  const flags = new Map<boolean, string>([[true, "yes"], [false, "no"]]);
  const maybe = new Map<i64 | null, string>([[null, "none"], [n, "n"], [0, "zero"]]);
  const names = new Set<string | null>(["a", null, "a", null]);
  const bytes = new Set<u8>([1, 2, 1]);
  const small = new Set<f32>([toF32(0.1), toF32(0.1)]);
  return `${sizes.get("large") ?? 0} ${flags.get(n > 0) ?? ""} ${maybe.get(null) ?? "?"} ${maybe.size} ${names.size} ${names.has(null)} ${bytes.size} ${small.size}`;
}

export function nullValues(n: i64): string {
  const m = new Map<string, i64 | null>();
  m.set("a", null).set("b", n);
  return `${m.has("a")} ${m.get("a") ?? -5} ${m.get("b") ?? -5} ${m.size}`;
}

export function rows(n: i64): string {
  const by = Map.groupBy(rowsOf(n % 40), (r) => r.id);
  const parts: string[] = [];
  by.forEach((group, id) => {
    parts.push(`${id}:${group.map((r) => r.n).join(",")}`);
  });
  return parts.join(" ");
}

export function store(n: i64): string {
  const s: Store = { rows: new Map(), seen: new Set() };
  for (const r of rowsOf(n % 30)) {
    const old = s.rows.get(r.id);
    if (old === null) {
      s.rows.set(r.id, r);
    } else {
      old.n += r.n;
      old.tags.push(...r.tags);
    }
    for (const t of r.tags) s.seen.add(t);
  }
  return `${[...s.rows.values()].map((r) => `${r.id}/${r.n}/${r.tags.length}`).join(" ")} ${[...s.seen].join("")}`;
}

export function whileWalking(n: i64): string {
  const m = new Map<i64, i64>();
  for (let i = 0; i < 20; i++) m.set(i, i);
  const seen: string[] = [];
  for (const [k, v] of m) {
    seen.push(`${k}`);
    if (k === n % 20) {
      for (let i = 0; i < 18; i++) m.delete(i);
    }
    if (v < 100 && k > 15) m.set(k + 100, v + 100);
  }
  return seen.join(" ");
}

export function cleared(n: i64): string {
  const s = new Set<i64>([1, 2, 3, 4]);
  const out: i64[] = [];
  for (const x of s) {
    out.push(x);
    if (x === n % 5) {
      s.clear();
      s.add(10).add(11);
    }
  }
  return `${out.join(",")} ${s.size}`;
}

export function stepped(n: i64): string {
  const m = new Map<string, i64>([["a", 1], ["b", n]]);
  const it = m.entries();
  const out: string[] = [];
  let r = it.next();
  while (!r.done) {
    const pair = r.value;
    out.push(`${pair[0]}${pair[1]}`);
    if (out.length === 1) m.set("c", 7);
    r = it.next();
  }
  m.set("d", 8);
  return `${out.join(" ")} ${it.next().done} ${[...it].length}`;
}

export function copies(n: i64): string {
  const m = new Map([["a", 1], ["b", 2], ["c", n]]);
  m.delete("a");
  const c = new Map(m);
  c.set("z", 26);
  m.set("b", 5);
  const s = new Set(c.keys());
  const t = new Set(s);
  t.delete("b");
  const list = Array.from(c, ([k, v]) => `${k}${v}`).join("");
  const fresh = new Map([...m].map(([k, v]) => [v, k] as const));
  return `${show(m, (v) => `${v}`)} ${list} ${[...s].join("")} ${[...t].join("")} ${show(fresh, (v) => v)}`;
}

export function sets(n: i64): string {
  const a = new Set([1, 2, 3, 4, n]);
  const b = new Set<i64>([3, 4, 5]);
  const list = (s: ReadonlySet<i64>): string => [...s].join(",");
  const same = `${a.isSubsetOf(b)} ${a.isSupersetOf(new Set([1, 2]))} ${a.isDisjointFrom(new Set([99]))}`;
  return `${list(a.union(b))} ${list(b.intersection(a))} ${list(a.difference(b))} ${list(a.symmetricDifference(b))} ${same}`;
}

export function listWalks(n: i64): string {
  const xs = [5, n, 7];
  let out = "";
  for (const [i, x] of xs.entries()) out += `${i}:${x} `;
  for (const i of xs.keys()) out += `${i}`;
  for (const x of xs.values()) out += `,${x}`;
  const pairs = [...xs.entries()];
  const index = new Map(xs.entries());
  return `${out} ${pairs.length} ${index.get(1) ?? 0} ${Array.from(xs.keys()).join("")}`;
}

export function spreadIn(n: i64): i64 {
  const m = new Map<string, i64>([["a", 4], ["b", n]]);
  return Math.max(...m.values()) + [...m.values(), 1].length;
}

export function forEachBoth(n: i64): i64 {
  const s = new Set<i64>([1, 2, n]);
  const m = new Map<i64, i64>([[1, 2], [n, 3]]);
  let sum = 0;
  s.forEach((x) => {
    sum += x % 1000;
  });
  m.forEach((v, k) => {
    if (k === n) return;
    sum += v * 10 + k;
  });
  return sum;
}

export function texts(n: i64): i64 {
  const s = new Set<string>();
  for (let i = 0; i < 300; i++) {
    s.add("x".repeat(i % 20) + `${i % 100}`);
    s.add("가나다".slice(0, i % 4) + `${n % 3}`);
  }
  return s.size;
}
