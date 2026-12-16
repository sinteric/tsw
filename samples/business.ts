type LineResult = { kind: "ok"; total: i64 } | { kind: "err"; code: i64 };

function rhe(n: i64, d: i64): i64 {
  let q = idiv(n, d);
  let r = n % d;
  if (r < 0) {
    q -= 1;
    r += d;
  }
  const twice = r * 2;
  if (twice > d) {
    q += 1;
  } else if (twice === d && q % 2 !== 0) {
    q += 1;
  }
  return q;
}

class Invoice {
  readonly customer: i64;
  private qty: i64[];
  private price: i64[];
  private discount: i64 = 0;
  closed: boolean = false;

  constructor(customer: i64) {
    this.customer = customer;
    this.qty = [];
    this.price = [];
  }

  addLine(q: i64, p: i64): LineResult {
    if (this.closed) {
      return { kind: "err", code: 1 };
    }
    if (q <= 0) {
      return { kind: "err", code: 2 };
    }
    if (p < 0) {
      return { kind: "err", code: 3 };
    }
    this.qty.push(q);
    this.price.push(p);
    return { kind: "ok", total: this.total() };
  }

  setDiscount(bp: i64): LineResult {
    if (bp < 0 || bp > 5000) {
      return { kind: "err", code: 4 };
    }
    this.discount = bp;
    return { kind: "ok", total: this.total() };
  }

  subtotal(): i64 {
    let s: i64 = 0;
    for (let i: i64 = 0; i < this.qty.length; i++) {
      s += (this.qty[i] ?? 0) * (this.price[i] ?? 0);
    }
    return s;
  }

  total(): i64 {
    const s = this.subtotal();
    return s - rhe(s * this.discount, 10000);
  }

  lines(): i64 {
    return this.qty.length;
  }

  close(): void {
    this.closed = true;
  }
}

class Tally {
  ok: i64 = 0;
  sum: i64 = 0;
  errs: i64[];

  constructor() {
    this.errs = [0, 0, 0, 0, 0];
  }

  record(r: LineResult): void {
    switch (r.kind) {
      case "ok":
        this.ok += 1;
        this.sum += r.total;
        break;
      case "err":
        this.errs[r.code] += 1;
        break;
    }
  }

  checksum(): i64 {
    let c = this.ok * 1000003 + this.sum;
    for (let i: i64 = 0; i < this.errs.length; i++) {
      c = c * 31 + (this.errs[i] ?? 0);
    }
    return c;
  }
}

function fill(inv: Invoice, seed: i64, n: i64): LineResult {
  let last: LineResult = { kind: "ok", total: 0 };
  for (let k: i64 = 0; k < n; k++) {
    const q = (seed * 7 + k * 3) % 11 - 1;
    const p = (seed * 13 + k * 5) % 1000 - 3;
    const r = inv.addLine(q, p);
    if (r.kind === "err") {
      return r;
    }
    last = r;
  }
  return last;
}

export function run(n: i64): i64 {
  const t = new Tally();
  for (let i: i64 = 0; i < n; i++) {
    const inv = new Invoice(i % 97);
    const r = fill(inv, i, 1 + i % 5);
    t.record(r);
    const d = inv.setDiscount((i * 37) % 6000);
    t.record(d);
    inv.close();
    const late = inv.addLine(1, 1);
    assert(late.kind === "err");
    t.sum += inv.lines() + inv.customer;
  }
  return t.checksum();
}
