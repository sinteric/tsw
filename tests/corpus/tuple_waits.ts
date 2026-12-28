declare function askLater(n: i64): Promise<i64>;
declare function getNum(n: i64): i64;
async function load(x: i64): Promise<i64> {
  return (await askLater(x)) + x;
}
export async function run(k: i64): Promise<string> {
  const t: [i64, i64, i64] = [k, 2, 3];
  let out = "";
  for (const x of t) {
    out += `${await load(x)},`;
    t[2] += 1;
  }
  const all = await Promise.all(t.map((x) => load(x)));
  const [a, b] = await Promise.all([load(1), load(2)]);
  const both = await Promise.all(
    t.map(async (x, i) => {
      const y = await load(x);
      t[1] = y;
      return y + i;
    }),
  );
  const sum = t.reduce(
    (s, x) => {
      t[2] = 5;
      return s + x;
    },
    await load(4),
  );
  for (const x of [await load(1), 5] as [i64, i64]) out += `${x};`;
  return `${out} ${all.join()} ${a} ${b} ${both.join()} ${sum} ${t.join()}`;
}
