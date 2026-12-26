import * as money from "./money.ts";

export type Item = { name: string; price: money.Money };

export function total(items: readonly Item[]): money.Money {
  return items.reduce((sum, item) => money.add(sum, item.price), money.money(0));
}

export function longest(items: readonly Item[]): Item | null {
  return items.reduce<Item | null>(
    (best, item) => (best === null || item.name.length > best.name.length ? item : best),
    null,
  );
}
