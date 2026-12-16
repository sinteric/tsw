declare class Item {
  price(): i64;
  stock(): i64;
  paint(f: (x: i64) => i64): i64;
  onSold(f: (left: i64) => i64): Item;
}

declare function getItem(k: i64): Item;
declare function getNum(k: i64): i64;
declare function later(f: () => i64): void;

function twice(x: i64): i64 {
  return x * 2;
}

function sold(left: i64): i64 {
  return left * 100;
}

export function paintNowOnItem(n: i64): i64 {
  const base = n % 1000;
  return getItem(n).paint((x) => x + base);
}

export function paintTopOnItem(n: i64): i64 {
  const it = getItem(n);
  return it.paint(twice) + it.price();
}

export function keepOnItem(n: i64): i64 {
  const k = n;
  const it = getItem(n);
  it.onSold((left) => left + k);
  return it.stock();
}

export function chainKeeps(n: i64): i64 {
  const tag = n % 97;
  return getItem(n)
    .onSold((left) => left * tag)
    .onSold(sold)
    .onSold((left: i64): i64 => {
      let t = 0;
      for (let i = 0; i <= left; i++) {
        t += i + tag;
      }
      return t;
    })
    .price();
}

export function chainThenPaint(n: i64): i64 {
  const m = n % 13;
  return getItem(n)
    .onSold((left) => getNum(left + m))
    .paint((x) => x * m);
}

export function keepFromItemPaint(n: i64): i64 {
  const it = getItem(n);
  return it.paint((x) => {
    const y = x + 1;
    later(() => y * 3);
    return y;
  });
}

export function keepInLoopOnItems(n: i64): i64 {
  let sum = 0;
  for (let i = 0; i < 3; i++) {
    const at = n + i;
    const it = getItem(at);
    it.onSold((left) => left - at);
    sum += it.stock();
  }
  return sum;
}

class Shelf {
  key: i64;
  constructor(key: i64) {
    this.key = key;
  }
  arm(): i64 {
    const k = this.key;
    return getItem(k).onSold((left) => left + k).stock();
  }
}

export function fromClassMethod(n: i64): i64 {
  return new Shelf(n).arm();
}

export function trapInKept(n: i64): i64 {
  const lim = n;
  getItem(n).onSold((left) => {
    assert(lim < 5);
    return left;
  });
  later(() => lim);
  return 0;
}
