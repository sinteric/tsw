interface Doc { title: string; size: number; on: boolean; note?: string }
function get<K extends keyof Doc>(d: Doc, key: K): Doc[K] { return d[key]; }
function put<K extends keyof Doc>(d: Doc, key: K, v: Doc[K]): void { d[key] = v; }
function withField<K extends keyof Doc>(d: Doc, key: K, v: Doc[K]): Doc { return { ...d, [key]: v }; }
function gen<T extends object, K extends keyof T>(d: T, key: K, v: T[K]): T { return { ...d, [key]: v }; }
function some<K extends keyof Doc>(d: Partial<Doc>, key: K, v: Doc[K]): Partial<Doc> { return { ...d, [key]: v }; }
type Wide = { title: string | null; size: number; on: boolean; note?: string };
function wide<K extends keyof Doc>(d: Wide, key: K, v: Doc[K]): Wide { d[key] = v; return { ...d, [key]: v }; }

export function updated(n: number): string {
  const d: Doc = { title: "a", size: 1, on: true };
  put(d, "size", n / 2);
  const e = withField(withField(d, "title", "b"), "size", n);
  const g = gen(e, "on", false);
  return `${get(d, "size")}${e.title}${e.size}${g.on}${get(g, "title")}`;
}

export function widened(n: number): string {
  const p = some(some({}, "title", "x"), "size", n);
  const q = wide(wide({ title: null, size: 1, on: true }, "title", "z"), "size", n * 2);
  return `${p.title ?? "-"}${p.size ?? 0}${p.on ?? "no"}${q.title ?? "none"}${q.size}`;
}

function groupBy<T, K extends string>(items: T[], key: (item: T) => K): Record<K, T[]> {
  return items.reduce(
    (groups, item) => {
      const k = key(item);
      (groups[k] ||= []).push(item);
      return groups;
    },
    {} as Record<K, T[]>,
  );
}
function count<K extends string>(all: K[]): Partial<Record<K, number>> {
  const out: Partial<Record<K, number>> = {};
  for (const k of all) out[k] = (out[k] ?? 0) + 1;
  return out;
}
type P = "a" | "b";
export function grouped(n: i64): string {
  const g = groupBy([1, 2, 3, n], (x) => `${x % 2}`);
  const all: P[] = n > 1 ? ["a", "a", "b"] : ["a"];
  const c = count(all);
  return `${Object.keys(g).join()} ${Object.values(g).map((x) => x.length).join()} ${c.a ?? 0}${c.b ?? 0}`;
}
