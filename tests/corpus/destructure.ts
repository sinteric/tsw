type Item = { name: string; price: i64; tags: string[] };

class Box {
  w: i64;
  h: i64;
  constructor(w: i64, h: i64) {
    this.w = w;
    this.h = h;
  }
}

export function total(n: i64): i64 {
  const it: Item = { name: `n${n}`, price: n * 3, tags: ["a"] };
  const { price, name, tags: ts } = it;
  let { price: p } = it;
  p += 1;
  ts.push("b");
  return price + p + name.length + it.tags.length;
}

export function area(n: i64): i64 {
  const { w, h } = new Box(n % 100, 7);
  return w * h;
}
