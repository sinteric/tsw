import * as shop from "./lib/index.ts";
import * as cash from "./lib/money.ts";
import { type Item, twice } from "./lib/index.ts";

export { labelled } from "./lib/index.ts";
export { twice as twice } from "./lib/more.ts";

function items(n: i64): shop.Item[] {
  const out: Item[] = [];
  for (let i = 0; i < n % 7; i++) {
    out.push({ name: "x".repeat(i % 4), price: shop.money(i * 10 + n % 5) });
  }
  return out;
}

export function totalled(n: i64): string {
  const total = shop.total(items(n));
  return shop.text(total);
}

export function longestName(n: i64): string {
  const longest = shop.longest(items(n));
  return longest?.name ?? "none";
}

export function purse(n: i64): string {
  const purse = new shop.Purse(100);
  const other: cash.Purse = cash.Purse.made(50);
  try {
    purse.take(n % 200);
    other.take(n % 60);
    return `${purse.take(1)} ${other.take(1)}`;
  } catch (e) {
    if (e instanceof cash.TooMuch) {
      return `${e.name} ${e.cents} ${e instanceof shop.TooMuch}`;
    }
    throw e;
  }
}

export function pairs(n: i64): string {
  const p: cash.Pair<i64, string> = cash.pair(twice(n % 1000), shop.SHOP);
  const q = cash.pair<typeof cash.RATE, Item[]>(cash.RATE, items(n));
  return `${p.left} ${p.right} ${q.left} ${q.right.length} ${cash.FREE.cents === shop.FREE.cents}`;
}

export function passed(n: i64): string {
  return [n % 9, 2, 3].map(shop.twice).map((k) => shop.labelled(k)).join();
}

export function read(n: i64): string {
  const read = parseJson<cash.Money>(`{ "cents": ${n % 100}, "currency": "EUR" }`);
  return read.ok ? shop.text(read.value) : read.error;
}
