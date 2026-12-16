declare class Order {
  customer(): i64;
  amount(): i64;
}

declare class Customer {
  region(): i64;
  tier(): i64;
}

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

export function onOrder(o: Order): i64 {
  return o.customer();
}

export function onCustomer(c: Customer): i64 {
  return c.region();
}

export function onRate(o: Order, c: Customer, rate: i64): i64 {
  const amt = o.amount();
  const disc = c.tier() > 2 ? 50 : 0;
  return amt + rhe(amt * (rate - disc), 10000);
}
