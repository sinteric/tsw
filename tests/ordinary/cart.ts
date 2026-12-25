export interface Product {
  readonly id: string;
  readonly name: string;
  readonly priceCents: number;
}

export interface CartLine {
  readonly product: Product;
  readonly quantity: number;
}

export type Coupon =
  | { kind: "percentage"; percent: number }
  | { kind: "amount"; cents: number };

export class Cart {
  #lines = new Map<string, CartLine>();
  #coupon: Coupon | undefined;

  get lines(): CartLine[] {
    return [...this.#lines.values()];
  }

  add(product: Product, quantity = 1): void {
    const current = this.#lines.get(product.id)?.quantity ?? 0;
    this.#set(product, current + quantity);
  }

  setQuantity(productId: string, quantity: number): void {
    const line = this.#lines.get(productId);
    if (line) this.#set(line.product, quantity);
  }

  applyCoupon(coupon: Coupon): void {
    this.#coupon = coupon;
  }

  get totalCents(): number {
    const subtotal = this.lines.reduce(
      (sum, { product, quantity }) => sum + product.priceCents * quantity,
      0,
    );
    return Math.max(0, subtotal - this.#discount(subtotal));
  }

  #set(product: Product, quantity: number): void {
    if (!Number.isInteger(quantity) || quantity < 0) {
      throw new RangeError(`Invalid quantity: ${quantity}`);
    }
    if (quantity === 0) this.#lines.delete(product.id);
    else this.#lines.set(product.id, { product, quantity });
  }

  #discount(subtotal: number): number {
    switch (this.#coupon?.kind) {
      case "percentage":
        return Math.round((subtotal * this.#coupon.percent) / 100);
      case "amount":
        return this.#coupon.cents;
      case undefined:
        return 0;
    }
  }
}
