declare class Order {
  customer(): i64;
  amount(): i64;
}

declare class Customer {
  region(): i64;
  tier(): i64;
}

declare function getOrder(id: i64): Order;
declare function getCustomer(id: i64): Customer;
declare function getRate(region: i64): i64;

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

export function quoteFlat(orderId: i64): i64 {
  const o = getOrder(orderId);
  const c = getCustomer(o.customer());
  const rate = getRate(c.region());
  const amt = o.amount();
  const disc = c.tier() > 2 ? 50 : 0;
  return amt + rhe(amt * (rate - disc), 10000);
}
