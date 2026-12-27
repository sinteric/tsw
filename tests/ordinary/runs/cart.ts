export function bought(n: i64): string {
  const cart = new Cart();
  const pen: Product = { id: "pen", name: "Pen", priceCents: 250 };
  const pad: Product = { id: "pad", name: "Pad", priceCents: 999 };
  cart.add(pen);
  cart.add(pad, n);
  cart.add(pen, 2);
  const before = cart.totalCents;
  if (n % 3 === 1) cart.applyCoupon({ kind: "percentage", percent: 15 });
  if (n % 3 === 2) cart.applyCoupon({ kind: "amount", cents: 500 });
  const after = cart.totalCents;
  cart.setQuantity("pen", 0);
  const names = cart.lines.map((l) => `${l.product.name} ${l.quantity}`);
  return `${before} ${after} ${cart.totalCents} ${names.join()}`;
}

export function refusedQuantity(n: i64): string {
  try {
    new Cart().add({ id: "a", name: "A", priceCents: 1 }, n - 2);
    return "ok";
  } catch (e) {
    return `${e}`;
  }
}
