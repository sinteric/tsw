function a1(n: i64) { return a2(n).map((x) => a3(x)); }
function a2(n: i64) { const k = a3(n); return [k, k + 1]; }
function a3(n: i64) { return n * 3; }
class Box<T> { v: T; constructor(v: T) { this.v = v; } get2() { return [this.v, this.v]; } map<U>(f: (x: T) => U) { return f(this.v); } }
export function t(n: i64) { return a1(n).length; }
