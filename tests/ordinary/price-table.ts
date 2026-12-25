export interface Tier {
  minQuantity: number;
  unitPrice: number;
}

export type PriceTable = Readonly<Record<string, readonly Tier[]>>;

export interface OrderLine {
  product: string;
  quantity: number;
}

export interface NextTier {
  unitsNeeded: number;
  unitPrice: number;
}

function tiersFor(table: PriceTable, product: string): readonly Tier[] {
  const tiers = Object.hasOwn(table, product) ? table[product] : undefined;
  if (!tiers) throw new Error(`Unknown product: ${product}`);
  return tiers;
}

export function unitPrice(tiers: readonly Tier[], quantity: number): number {
  const tier = tiers
    .filter((t) => t.minQuantity <= quantity)
    .sort((a, b) => b.minQuantity - a.minQuantity)[0];
  if (!tier) throw new RangeError(`No price for quantity ${quantity}`);
  return tier.unitPrice;
}

export function orderTotal(table: PriceTable, order: readonly OrderLine[]): number {
  const cents = order.reduce((sum, { product, quantity }) => {
    if (quantity === 0) return sum;
    return sum + Math.round(unitPrice(tiersFor(table, product), quantity) * quantity * 100);
  }, 0);
  return cents / 100;
}

export function nextCheaperTier(tiers: readonly Tier[], quantity: number): NextTier | undefined {
  const current = unitPrice(tiers, quantity);
  const next = tiers
    .filter((t) => t.minQuantity > quantity && t.unitPrice < current)
    .sort((a, b) => a.minQuantity - b.minQuantity)[0];
  return next && { unitsNeeded: next.minQuantity - quantity, unitPrice: next.unitPrice };
}
