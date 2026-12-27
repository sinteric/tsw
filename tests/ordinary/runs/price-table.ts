export function priced(n: i64): string {
  const pen: Tier[] = [
    { minQuantity: 10, unitPrice: 1.15 },
    { minQuantity: 1, unitPrice: 1.5 },
    { minQuantity: 100, unitPrice: 0.99 },
  ];
  const table: PriceTable = {
    pen,
    pad: [{ minQuantity: 5, unitPrice: 3.333 }],
  };
  const quantity = toF64(n);
  try {
    const next = nextCheaperTier(pen, quantity);
    const total = orderTotal(table, [
      { product: "pen", quantity },
      { product: "pad", quantity: quantity * 5 },
      { product: n > 90 ? "ink" : "pen", quantity: 0 },
    ]);
    return `${total} ${next ? `${next.unitsNeeded} more at ${next.unitPrice}` : "best"}`;
  } catch (e) {
    return `${e}`;
  }
}

export function unknownProduct(n: i64): string {
  try {
    return `${orderTotal({}, [{ product: "toString", quantity: toF64(n) }])}`;
  } catch (e) {
    return `${e}`;
  }
}
