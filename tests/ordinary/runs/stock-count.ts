export function moved(n: i64): string {
  const quantity = toF64(n);
  const { stock, refused } = applyMovements({ pen: { shop: 5, store: 20 }, pad: {} }, [
    { type: "in", product: "ink", to: "store", quantity },
    { type: "out", product: "pen", from: "shop", quantity },
    { type: "move", product: "pen", from: "store", to: "shop", quantity: quantity * 2 },
    { type: "move", product: "pad", from: "store", to: "shop", quantity: 1 },
  ]);
  const lines = Object.entries(stock).map(([product, places]) => {
    const each = Object.entries(places).map(([place, count]) => `${place}=${count}`);
    return `${product} ${each.join()}`;
  });
  return `${lines.join("; ")} | ${refused.map((r) => `${r.movement.type}: ${r.reason}`).join("; ")}`;
}
