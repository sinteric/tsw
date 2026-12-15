declare class Order {
  customer(): i64;
  amount(): i64;
}

declare class Customer {
  region(): i64;
  tier(): i64;
}

declare function fetchOrder(id: i64): Promise<Order>;
declare function fetchCustomer(id: i64): Promise<Customer>;
declare function fetchRate(region: i64): Promise<i64>;

type Quote = { kind: "ok"; amount: i64; rate: i64 } | { kind: "err"; code: i64 };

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

export async function quoteFlat(orderId: i64): Promise<i64> {
  const o = await fetchOrder(orderId);
  const c = await fetchCustomer(o.customer());
  const rate = await fetchRate(c.region());
  const amt = o.amount();
  const disc = c.tier() > 2 ? 50 : 0;
  return amt + rhe(amt * (rate - disc), 10000);
}

async function customerRate(cid: i64): Promise<i64> {
  const c = await fetchCustomer(cid);
  const r = await fetchRate(c.region());
  if (c.tier() > 2) {
    return r - 50;
  }
  return r;
}

export async function quote(orderId: i64): Promise<i64> {
  const o = await fetchOrder(orderId);
  const rate = await customerRate(o.customer());
  const amt = o.amount();
  return amt + rhe(amt * rate, 10000);
}

async function safeQuote(orderId: i64): Promise<Quote> {
  const o = await fetchOrder(orderId);
  if (o.amount() <= 0) {
    return { kind: "err", code: 1 };
  }
  const rate = await customerRate(o.customer());
  if (rate > 900) {
    return { kind: "err", code: 2 };
  }
  return { kind: "ok", amount: o.amount(), rate: rate };
}

export async function pick(orderId: i64): Promise<i64> {
  const q = await safeQuote(orderId);
  switch (q.kind) {
    case "ok": {
      const extra = await fetchRate(0);
      return q.amount + rhe(q.amount * q.rate, 10000) + extra;
    }
    case "err":
      return -q.code;
  }
}

export async function batch(first: i64, n: i64): Promise<i64> {
  const amounts: i64[] = [];
  let sum: i64 = 0;
  for (let i: i64 = 0; i < n; i++) {
    const o = await fetchOrder(first + i);
    amounts.push(o.amount());
    if (o.amount() > 500) {
      const r = await customerRate(o.customer());
      sum += r;
    }
  }
  let m: i64 = 0;
  for (let i: i64 = 0; i < amounts.length; i++) {
    const a = amounts[i] ?? 0;
    if (a > m) {
      m = a;
    }
  }
  return sum * 7 + m * 3 + amounts.length;
}

class Cart {
  total: i64 = 0;
  count: i64 = 0;

  async add(id: i64): Promise<i64> {
    const o = await fetchOrder(id);
    this.total += o.amount();
    this.count += 1;
    return this.total;
  }
}

export async function cart(first: i64): Promise<i64> {
  const c = new Cart();
  const a = await c.add(first);
  const b = await c.add(first + 1);
  await c.add(first + 2);
  return a + b * 3 + c.total * 5 + c.count;
}
