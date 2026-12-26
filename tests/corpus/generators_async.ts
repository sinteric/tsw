declare function loadNum(k: i64): Promise<i64>;
declare function askLater(k: i64): Promise<i64>;
type Row = { name: string; n: i64 };
function* rows(n: i64, said: string[]): Generator<Row> {
  const seen = new Map<string, i64>();
  try {
    for (let i = 0; i < n; i++) {
      const name = `r${i}`;
      seen.set(name, i);
      yield { name, n: i + seen.size };
    }
  } finally {
    said.push(`closed ${seen.size}`);
  }
}
export async function across(n: i64): Promise<string> {
  const said: string[] = [];
  for (const r of rows(4, said)) {
    const got = await loadNum(r.n);
    said.push(`${r.name}=${got}`);
    if (got === n) {
      break;
    }
  }
  return said.join(" ");
}
export async function twoAtOnce(n: i64): Promise<string> {
  const said: string[] = [];
  const a = rows(5, said);
  const b = rows(5, said);
  a.next();
  let out = "";
  while (true) {
    const x = a.next();
    const y = b.next();
    if (x.done || y.done) {
      break;
    }
    out += `${x.value.name}${y.value.name}${await loadNum(x.value.n + y.value.n)} `;
  }
  return `${out}${[...b].length} ${said.join(" ")} ${n}`;
}
export async function failing(n: i64): Promise<string> {
  const said: string[] = [];
  try {
    for (const r of rows(4, said)) {
      said.push(`${await askLater(r.n + n)}`);
    }
  } catch (e) {
    said.push("refused");
  }
  return said.join(" ");
}
export async function inside(n: i64): Promise<string> {
  function* near(): Generator<i64> {
    yield n;
    yield n + 1;
  }
  let out = "";
  for (const x of near()) {
    for (const y of near()) {
      out += `${x}${await loadNum(y)},`;
    }
  }
  return out;
}
