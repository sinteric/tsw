declare class Item {
  price(): i64;
  stock(): i64;
}

declare class Order {
  customer(): i64;
  amount(): i64;
}

declare function getItem(k: i64): Item;
declare function getOrder(k: i64): Order;
declare function applyNow(f: (x: i64) => i64): i64;
declare function later(f: () => i64): void;
declare function laterWith(f: (x: i64) => i64): void;
declare function laterText(f: () => string): void;
declare function laterVoid(f: () => void): void;

type Pair = { item: Item; qty: i64 };

export function applyWithItem(n: i64): i64 {
  const it = getItem(n);
  return applyNow((x) => it.price() * x + it.stock());
}

export function keepItem(n: i64): i64 {
  const it = getItem(n);
  later(() => it.price());
  laterWith((x) => it.stock() + x);
  return it.stock();
}

export function keepTwo(n: i64): i64 {
  const it = getItem(n);
  const o = getOrder(n + 1);
  later(() => it.price() + o.amount());
  laterText(() => `order of ${o.customer()} at ${it.price()}`);
  return 0;
}

export function keepAfterGarbage(n: i64): i64 {
  const it = getItem(n);
  const words: string[] = [];
  for (let i = 0; i < 20; i++) {
    words.push(`w${i}`);
  }
  later(() => it.price() + words.length);
  const o = getOrder(n);
  laterText(() => words.map((w) => `${w}${o.customer()}`).reduce((a, b) => a + b, ""));
  return 0;
}

export function keepInStruct(n: i64): i64 {
  const p: Pair = { item: getItem(n), qty: n % 10 };
  later(() => p.item.price() * p.qty);
  return p.qty;
}

export function keepNullableItem(n: i64): i64 {
  let found: Item | null = null;
  if (n % 2 === 0) {
    found = getItem(n);
  }
  const it = found;
  later(() => {
    if (it === null) {
      return 0;
    }
    return it.stock();
  });
  return 0;
}

export function keepChained(n: i64): i64 {
  const it = getItem(n);
  laterVoid(() => {
    const p = it.price();
    later(() => p + it.stock());
    laterVoid(() => {
      later(() => it.price() * 2);
    });
  });
  return 0;
}

export function keepFromApplier(n: i64): i64 {
  const it = getItem(n);
  return applyNow((x) => {
    later(() => it.stock() + x);
    return x;
  });
}

export function keepAlias(n: i64): i64 {
  const it = getItem(n);
  later(() => {
    const same = it;
    return same.price() + same.stock();
  });
  return 0;
}

export function keepInLoop(n: i64): i64 {
  let sum = 0;
  for (let i = 0; i < 3; i++) {
    const it = getItem(n + i);
    const at = i;
    sum += it.stock();
    later(() => it.price() - at);
  }
  return sum;
}

class Shop {
  key: i64;
  constructor(key: i64) {
    this.key = key;
  }
  arm(): void {
    const it = getItem(this.key);
    later(() => it.price());
  }
}

export function fromMethod(n: i64): i64 {
  new Shop(n).arm();
  return n;
}

export function keepThenTrap(n: i64): i64 {
  const it = getItem(n);
  later(() => {
    assert(it.stock() < 3);
    return it.price();
  });
  later(() => it.stock());
  return 0;
}
