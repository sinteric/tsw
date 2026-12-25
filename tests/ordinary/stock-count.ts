export type Stock = Record<string, Record<string, number>>;

export type Movement =
  | { type: "in"; product: string; to: string; quantity: number }
  | { type: "out"; product: string; from: string; quantity: number }
  | { type: "move"; product: string; from: string; to: string; quantity: number };

export interface RefusedMovement {
  movement: Movement;
  reason: string;
}

export interface StockResult {
  stock: Stock;
  refused: RefusedMovement[];
}

type StockMap = Map<string, Map<string, number>>;

function toMap(stock: Stock): StockMap {
  return new Map(
    Object.entries(stock).map(([product, places]) => [product, new Map(Object.entries(places))]),
  );
}

function fromMap(stock: StockMap): Stock {
  return Object.fromEntries(
    [...stock].map(([product, places]) => [product, Object.fromEntries(places)]),
  );
}

function getQuantity(stock: StockMap, product: string, place: string): number {
  return stock.get(product)?.get(place) ?? 0;
}

function addQuantity(stock: StockMap, product: string, place: string, change: number): void {
  const places = stock.get(product) ?? new Map<string, number>();
  places.set(place, (places.get(place) ?? 0) + change);
  stock.set(product, places);
}

function findProblem(stock: StockMap, movement: Movement): string | undefined {
  const { product, quantity } = movement;
  if (!Number.isFinite(quantity) || quantity <= 0) {
    return `Quantity must be greater than zero, got ${quantity}`;
  }
  if (movement.type === "in") {
    return undefined;
  }
  const available = getQuantity(stock, product, movement.from);
  if (available < quantity) {
    return `Not enough ${product} in ${movement.from}: ${available} available, ${quantity} needed`;
  }
  return undefined;
}

export function applyMovements(starting: Stock, movements: readonly Movement[]): StockResult {
  const stock = toMap(starting);
  const refused: RefusedMovement[] = [];

  for (const movement of movements) {
    const reason = findProblem(stock, movement);
    if (reason !== undefined) {
      refused.push({ movement, reason });
      continue;
    }

    const { product, quantity } = movement;
    if (movement.type !== "in") {
      addQuantity(stock, product, movement.from, -quantity);
    }
    if (movement.type !== "out") {
      addQuantity(stock, product, movement.to, quantity);
    }
  }

  return { stock: fromMap(stock), refused };
}
