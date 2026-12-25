function wrap<T>(x: T) { return { v: x }; }
class Box<T> { v: T; constructor(v: T) { this.v = v; } get2() { return [this.v, this.v]; } }
function same<T>(x: T) { return new Box(x); }
function dup<T>(x: T) { return same(x).get2(); }
export function t(n: i64) { const fs = [n].map((x) => dup(x)); let s = 0; for (const f of fs) { for (const g of f) { s += g; } } return s; }
export function t2(n: i64) { let last = 0; for (let i = 0; i < 3; i++) { const d = dup(i + n); last = d[1] ?? 0; } return last; }
