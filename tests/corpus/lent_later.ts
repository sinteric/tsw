declare function loadNum(n: i64): Promise<i64>;
declare function later(f: () => i64): void;

type Item = { id: i64; parts: i64[] };
const ITEMS: Item[] = [{ id: 1, parts: [1, 2] }, { id: 2, parts: [3] }];

async function total(items: Item[], by: i64): Promise<i64> {
  let sum = 0;
  let last: Item | null = null;
  for (const it of items) {
    const n = await loadNum(it.id * by);
    sum += n + it.parts.length;
    last = it;
  }
  return sum + (last?.id ?? 0);
}

async function first(items: Item[]): Promise<Item | null> {
  await loadNum(1);
  return items[0] ?? null;
}

export async function run(n: i64): Promise<i64> {
  const it = await first(ITEMS);
  return (await total(ITEMS, n % 7)) + (it?.parts.length ?? 0);
}

function parts(items: Item[]): i64 {
  return items.reduce((n, it) => n + it.parts.length, 0);
}

export function arm(n: i64): void {
  const mine: Item[] = [{ id: n, parts: [n] }];
  later(() => parts(mine) + parts(ITEMS));
}
