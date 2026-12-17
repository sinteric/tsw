import { createInterface } from "node:readline";
import vm from "node:vm";

const PRELUDE = String.raw`
const __MIN = -(2n ** 63n);
const __MAX = 2n ** 63n - 1n;
class __Trap extends Error {}
class __Mixed extends Error {}
function __trap(m) { throw new __Trap(m); }
function __int(a, b, op) {
  if (typeof a !== "bigint" || typeof b !== "bigint") {
    throw new __Mixed(op + " needs i64 on both sides, got " + typeof a + " and " + typeof b);
  }
}
function __same(a, b, op) {
  if (typeof a !== typeof b || (typeof a !== "bigint" && typeof a !== "number")) {
    throw new __Mixed(op + " on " + typeof a + " and " + typeof b);
  }
  return typeof a === "bigint";
}
function __chk(r) {
  if (r < __MIN || r > __MAX) __trap("integer overflow");
  return r;
}
function __add(a, b) {
  if (typeof a === "string" || typeof b === "string") {
    if (typeof a !== "string" || typeof b !== "string") throw new __Mixed("+ on " + typeof a + " and " + typeof b);
    return a + b;
  }
  return __same(a, b, "+") ? __chk(a + b) : a + b; }
function __sub(a, b) { return __same(a, b, "-") ? __chk(a - b) : a - b; }
function __mul(a, b) { return __same(a, b, "*") ? __chk(a * b) : a * b; }
function __div(a, b) {
  if (__same(a, b, "/")) throw new __Mixed("/ on i64");
  return a / b;
}
function __rem(a, b) {
  __int(a, b, "%");
  if (b === 0n) __trap("division by zero");
  return a % b;
}
function __count(b) { if (b < 0n || b > 63n) __trap("shift count out of range"); }
function __shl(a, b) { __int(a, b, "<<"); __count(b); return __chk(a << b); }
function __shr(a, b) { __int(a, b, ">>"); __count(b); return a >> b; }
function __and(a, b) { __int(a, b, "&"); return a & b; }
function __or(a, b) { __int(a, b, "|"); return a | b; }
function __xor(a, b) { __int(a, b, "^"); return a ^ b; }
function __neg(a) {
  if (typeof a === "bigint") return __chk(-a);
  if (typeof a === "number") return -a;
  throw new __Mixed("- on " + typeof a);
}
function __inc(a) { return typeof a === "bigint" ? __chk(a + 1n) : __add(a, 1); }
function __dec(a) { return typeof a === "bigint" ? __chk(a - 1n) : __sub(a, 1); }
function __order(r) { return typeof r === "bigint" ? (r > 0n ? 1 : r < 0n ? -1 : 0) : r; }
function __len(a) { return BigInt(a.length); }
function __arr(o, m, args) {
  if (!Array.isArray(o)) return o[m](...args);
  const f = args[0];
  const g = (x, i) => f(x, BigInt(i));
  switch (m) {
    case "map": return o.map(g);
    case "filter": return o.filter(g);
    case "forEach": o.forEach((x, i) => { f(x, BigInt(i)); }); return undefined;
    case "some": return o.some(g);
    case "every": return o.every(g);
    case "find": { const r = o.find(g); return r === undefined ? null : r; }
    case "findIndex": return BigInt(o.findIndex(g));
    case "reduce": return o.reduce((a, x, i) => f(a, x, BigInt(i)), args[1]);
    case "sort": return o.sort((a, b) => __order(f(a, b)));
    case "toSorted": return o.toSorted((a, b) => __order(f(a, b)));
  }
  throw new Error("no array method " + m);
}
function __half(s) {
  return typeof s === "string" && /[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/.test(s);
}
function __str(o, m, args) {
  if (typeof o !== "string" && !(Array.isArray(o) && m === "join")) return o[m](...args);
  const r = o[m](...args.map((a) => (typeof a === "bigint" ? Number(a) : a)));
  if (__half(r) || (Array.isArray(r) && r.some(__half))) __trap("a string cannot hold half a character");
  return typeof r === "number" ? BigInt(r) : r;
}
function __inRange(a, i) {
  if (typeof i !== "bigint") throw new __Mixed("index is " + typeof i);
  return i >= 0n && i < BigInt(a.length);
}
function __get(a, i) { return __inRange(a, i) ? a[Number(i)] : null; }
function __set(a, i, v) {
  if (!__inRange(a, i)) __trap("index out of range");
  a[Number(i)] = v;
}
function __upd(a, i, f) {
  if (!__inRange(a, i)) __trap("index out of range");
  const j = Number(i);
  a[j] = f(a[j]);
}
function idiv(a, b) {
  __int(a, b, "idiv");
  if (b === 0n) __trap("division by zero");
  if (a === __MIN && b === -1n) __trap("integer overflow");
  return a / b;
}
function toF64(a) { __int(a, 0n, "toF64"); return Number(a); }
function toI64(x) {
  if (typeof x !== "number") throw new __Mixed("toI64 of " + typeof x);
  if (Number.isNaN(x) || x >= 9223372036854775808 || x < -9223372036854775808) __trap("toI64 out of range");
  return BigInt(Math.trunc(x));
}
function assert(c) { if (c !== true) { if (c !== false) throw new __Mixed("assert of " + typeof c); __trap("assert"); } }
function drop(x) {}
function __mod(a, m) { return ((a % m) + m) % m; }
function __num(k) { return __mod(k * 7919n + 13n, 1000003n); }
function __rate(r) { return 100n + __mod(r, 5n) * 17n; }
class __Item {
  constructor(k) { this.k = k; }
  price() { return __mod(this.k * 31n, 997n) - 100n; }
  stock() { return __mod(this.k, 7n); }
  paint(f) { return f(this.price()) ^ f(this.stock()); }
  onSold(f) { __kept.push([f, [this.stock()]]); return this; }
}
class __Order {
  constructor(k) { this.k = k; }
  customer() { return __mod(this.k, 50n) + 1n; }
  amount() { return __mod(this.k * 37n, 10007n) - 50n; }
}
class __Customer {
  constructor(k) { this.k = k; }
  region() { return __mod(this.k, 5n); }
  tier() { return __mod(this.k, 4n); }
}
function getNum(k) { __int(k, 0n, "getNum"); return __num(k); }
async function loadNum(k) { __int(k, 0n, "loadNum"); return __num(k); }
function getRate(r) { __int(r, 0n, "getRate"); return __rate(r); }
async function fetchRate(r) { __int(r, 0n, "fetchRate"); return __rate(r); }
function getItem(k) { __int(k, 0n, "getItem"); return new __Item(k); }
async function loadItem(k) { __int(k, 0n, "loadItem"); return new __Item(k); }
function getOrder(k) { __int(k, 0n, "getOrder"); return new __Order(k); }
async function fetchOrder(k) { __int(k, 0n, "fetchOrder"); return new __Order(k); }
function getCustomer(k) { __int(k, 0n, "getCustomer"); return new __Customer(k); }
async function fetchCustomer(k) { __int(k, 0n, "fetchCustomer"); return new __Customer(k); }
function __copy(v) {
  if (Array.isArray(v)) return v.map(__copy);
  if (v !== null && typeof v === "object" && Object.getPrototypeOf(v) === Object.prototype) {
    const o = {};
    for (const k of Object.keys(v)) o[k] = __copy(v[k]);
    return o;
  }
  return v;
}
class __Signal {
  constructor(v) { this.v = __copy(v); }
  get() { return __copy(this.v); }
  set(v) { this.v = __copy(v); }
}
function point(k) { __int(k, 0n, "point"); return { x: k, y: __mod(k, 1000n) * 2n }; }
function rows(n) {
  __int(n, 0n, "rows");
  const out = [];
  for (let i = 0n; i < __mod(n, 6n); i++) {
    out.push({ id: i * 10n + 1n, name: "r" + i + (i % 2n === 1n ? "가" : ""), done: i % 2n === 0n });
  }
  return out;
}
async function loadRows(n) { return rows(n); }
function total(rs) {
  let s = 0n;
  for (const r of rs) s = BigInt.asIntN(64, s + r.id + BigInt(r.name.length) + (r.done ? 100n : 0n));
  return s;
}
function half(k) { __int(k, 0n, "half"); return k % 2n === 0n ? k / 2n : null; }
function orZero(v) { return v === null ? 0n : v; }
function many(...rs) { return BigInt.asIntN(64, rs.reduce((s, r) => s + r.id, 0n)); }
function echoRows(rs) { return __copy(rs); }
function paintAt(f) { return f({ x: 3n, y: 4n }) ^ f({ x: -1n, y: 9n }); }
function styleOf(f) {
  let s = 0n;
  for (const k of [1n, 2n]) {
    const st = f(k);
    s += st.size + BigInt(st.color.length) * 10n + (st.bold ? 1000n : 0n) + (st.tag === null ? 7n : BigInt(st.tag.length) * 100n);
  }
  return s;
}
function signal(v) { return new __Signal(v); }
let __kept = [];
const __TEXTS = ["가나 abc", ""];
function paintNow(f) { return f(2n) ^ f(5n); }
function paintItem(k, f) { __int(k, 0n, "paintItem"); return f(new __Item(k)); }
function later(f) { __kept.push([f, []]); }
function laterWith(f) { __kept.push([f, [7n]]); }
function laterText(f) { __kept.push([f, []]); }
function laterVoid(f) { __kept.push([f, []]); }
function laterHear(f) { for (const t of __TEXTS) __kept.push([f, [t]]); }
function laterAsync(f) { __kept.push([f, []]); }
function laterAsyncWith(f) { __kept.push([f, [7n]]); }
function laterAsyncText(f) { __kept.push([f, []]); }
function laterAsyncVoid(f) { __kept.push([f, []]); }
function paintText(f) { let r = 0n; for (const t of __TEXTS) r ^= f(t); return r; }
const __LATER_MAX = 32;
function __later(from = 0, out = []) {
  for (let i = from; i < __kept.length && i < __LATER_MAX; i++) {
    const [f, args] = __kept[i];
    const before = __kept.length;
    let v;
    try {
      v = f(...args);
    } catch (e) {
      __kept.length = before;
      out.push(__fail(e));
      continue;
    }
    if (v instanceof Promise) {
      const fail = (e) => { __kept.length = before; return __fail(e); };
      return v.then(__out, fail).then((o) => { out.push(o); return __later(i + 1, out); });
    }
    out.push(__out(v));
  }
  return out;
}
function __out(v) {
  if (typeof v === "bigint") return { t: "i", v: String(v) };
  if (typeof v === "number") {
    if (Number.isNaN(v)) return { t: "nan" };
    const b = new DataView(new ArrayBuffer(8));
    b.setFloat64(0, v);
    return { t: "f", v: b.getBigUint64(0).toString(16) };
  }
  if (typeof v === "boolean") return { t: "b", v };
  if (typeof v === "string") return { t: "s", v };
  if (v === undefined) return { t: "v" };
  return { t: "error", m: "unsupported result " + typeof v };
}
function __fail(e) {
  if (e instanceof __Trap) return { t: "trap", m: e.message };
  if (e instanceof RangeError) return { t: "trap", m: e.message };
  return { t: "error", m: String(e && e.stack || e) };
}
function __invoke(f, args) {
  __kept = [];
  try {
    const r = globalThis[f](...args);
    if (r instanceof Promise) {
      return r.then((v) => {
        const o = __out(v);
        const later = __later();
        if (later instanceof Promise) return later.then((l) => { o.later = l; return o; });
        o.later = later;
        return o;
      }, __fail);
    }
    const o = __out(r);
    const later = __later();
    if (later instanceof Promise) return later.then((l) => { o.later = l; return o; });
    o.later = later;
    return o;
  } catch (e) {
    return __fail(e);
  }
}
`;

function arg(a) {
  if (a.t === "i") return BigInt(a.v);
  if (a.t === "b" || a.t === "s") return a.v;
  const b = new DataView(new ArrayBuffer(8));
  b.setBigUint64(0, BigInt("0x" + a.v));
  return b.getFloat64(0);
}

async function run(req) {
  const ctx = vm.createContext({});
  try {
    vm.runInContext(PRELUDE, ctx);
    vm.runInContext(req.js, ctx, { timeout: 5000 });
  } catch (e) {
    return { load: String(e && e.stack || e) };
  }
  const results = [];
  for (const c of req.calls) {
    ctx.__name = c.f;
    ctx.__args = c.args.map(arg);
    let r;
    try {
      r = await vm.runInContext("__invoke(__name, __args)", ctx, { timeout: 5000 });
    } catch (e) {
      r = { t: "error", m: String(e && e.message || e) };
    }
    results.push(r);
  }
  return { results };
}

const rl = createInterface({ input: process.stdin, crlfDelay: Infinity });
for await (const line of rl) {
  if (line.length === 0) continue;
  const out = await run(JSON.parse(line));
  process.stdout.write(JSON.stringify(out) + "\n");
}
