type Event<T> = { type: "added" | "changed"; row: T; at: i64 } | { type: "removed"; id: string } | { type: "cleared" };
type Plain = { type: "added" | "changed"; row: string; at: i64 };
interface Seen { last: Event<string> | null; count: i64 }

function shown<T>(e: Event<T>, text: (row: T) => string): string {
  switch (e.type) {
    case "added": return `+${text(e.row)}`;
    case "changed": return `~${text(e.row)}@${e.at}`;
    case "removed": return `-${e.id}`;
    case "cleared": return "0";
  }
}

function next(s: Seen, e: Event<string>): Seen {
  if (e.type === "cleared") return { last: null, count: 0 };
  return { last: e, count: s.count + 1 };
}

function plain(p: Plain): Event<string> { return p; }

export async function run(n: i64): Promise<string> {
  const rows: Event<string>[] = [];
  for (let i = 0; i < n % 5 + 1; i += 1) {
    const type = i % 2 === 0 ? "added" : "changed";
    rows.push({ type, row: `r${i}`, at: i });
  }
  rows.push(plain({ type: "changed", row: "p", at: await getNumLater(n) }));
  rows.push({ type: "removed", id: "x" });
  let seen: Seen = { last: null, count: 0 };
  for (const r of rows) seen = next(seen, r);
  const last = seen.last;
  const tail = last === null ? "none" : shown(last, (r) => r);
  const groups = new Map<string, i64>();
  for (const r of rows) groups.set(r.type, (groups.get(r.type) ?? 0) + 1);
  const numbers: Event<i64>[] = [{ type: "added", row: n, at: 1 }, { type: "cleared" }];
  return [...rows.map((r) => shown(r, (x) => x.toUpperCase())), tail, `${seen.count}`, [...groups].map(([k, v]) => `${k}${v}`).join(), numbers.map((e) => shown(e, (x) => `${x}`)).join()].join(" ");
}

async function getNumLater(n: i64): Promise<i64> { return await loadNum(n); }
declare function loadNum(k: i64): Promise<i64>;


export function kinds(n: i64): string {
  const key: "type" = "type";
  const e: Event<string> = n % 2 === 0 ? { type: "changed", row: "a", at: n } : { type: "removed", id: `${n}` };
  const word: Event<string>["type"] = e[key];
  const { type } = e;
  if (e.type === "removed") return word + e.id + type;
  const { row, at } = e;
  const copy = { ...e, at: at + 1 };
  return `${word}${type}${row}${copy.at}${copy.type}`;
}
