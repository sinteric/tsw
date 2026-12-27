declare function loadNum(n: i64): Promise<i64>;
interface Api { get: (id: i64) => Promise<string>; ping: () => Promise<void>; size: (n: i64) => Promise<number> }
type Row = { id: i64; name: string };

async function row(id: i64): Promise<Row> {
  const n = await loadNum(id);
  if (n % 4 === 1) throw new Error(`no row ${id}`);
  return { id, name: `r${n}` };
}
async function name(id: i64): Promise<string> { return (await row(id)).name; }
async function whole(id: i64): Promise<i64> { return (await loadNum(id)) + 1; }
async function ping(): Promise<void> { await loadNum(1); }

async function twice<T>(load: () => Promise<T>): Promise<T[]> { return [await load(), await load()]; }
async function orElse<T>(load: () => Promise<T>, other: (e: unknown) => T): Promise<T> {
  try { return await load(); } catch (e) { return other(e); }
}
async function each<T, R>(xs: readonly T[], work: (x: T, i: i64) => Promise<R>): Promise<R[]> {
  const out: R[] = [];
  for (let i = 0; i < xs.length; i += 1) out.push(await work(xs[i]!, i));
  return out;
}
class Repo {
  constructor(private readonly base: i64) {}
  async find(id: i64): Promise<Row> { return await row(this.base + id); }
  both(): (id: i64) => Promise<Row> { const base = this.base; return (id) => row(base + id); }
}

export async function run(n: i64): Promise<string> {
  const api: Api = { get: (id) => name(id), ping: () => ping(), size: (k) => whole(k) };
  await api.ping();
  const repo = new Repo(n);
  const got = await orElse(() => repo.find(1), (e) => ({ id: -1, name: e instanceof Error ? e.message : "?" }));
  const names = await orElse(() => each([n, n + 1], (id, i) => name(id + i)), () => ["none"]);
  const all = await orElse(() => Promise.all([whole(1), whole(n)]), () => [0, 0]);
  const pair = await twice(() => whole(n));
  const back = await orElse(() => repo.both()(2), () => ({ id: 0, name: "back" }));
  let size = 0.5;
  size += await api.size(n);
  return [got.name, names.join("+"), `${all[0]},${all[1]}`, pair.join("+"), back.name, `${size}`].join("|");
}
