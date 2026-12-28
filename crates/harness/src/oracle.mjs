import { createInterface } from "node:readline";
import vm from "node:vm";
import { readFileSync } from "node:fs";

const PRELUDE = String.raw`
const __MIN = -(2n ** 63n);
const __MAX = 2n ** 63n - 1n;
class __Trap extends Error {}
class __Mixed extends Error {}
class __Error extends Error {}
const __Range = RangeError;
const __Type = TypeError;
const __URI = URIError;
const __RangeError = class RangeError extends __Error { name = "RangeError"; };
const __TypeError = class TypeError extends __Error { name = "TypeError"; };
const __URIError = class URIError extends __Error { name = "URIError"; };
globalThis.RangeError = __RangeError;
globalThis.TypeError = __TypeError;
globalThis.URIError = __URIError;
const __decode = decodeURIComponent;
globalThis.decodeURIComponent = (t) => {
  try {
    return __decode(t);
  } catch (e) {
    if (e instanceof __URI) throw new __URIError(e.message);
    throw e;
  }
};
let __stopped = false;
function __trap(m) { __stopped = true; throw new __Trap(m); }
function __caught(e) {
  if (!(e instanceof __Error)) { __stopped = true; throw e; }
  return e;
}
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
const __BITS = { i8: 8, i16: 16, i32: 32, i64: 64, u8: 8, u16: 16, u32: 32, u64: 64 };
function __lo(t) { t = t ?? "i64"; return t[0] === "u" ? 0n : -(2n ** BigInt(__BITS[t] - 1)); }
function __hi(t) { t = t ?? "i64"; return t[0] === "u" ? 2n ** BigInt(__BITS[t]) - 1n : 2n ** BigInt(__BITS[t] - 1) - 1n; }
function __chk(r, t) {
  if (r < __lo(t) || r > __hi(t)) __trap("integer overflow");
  return r;
}
function __fl(r, t) { return t === "f32" ? Math.fround(r) : r; }
function __add(a, b, t) {
  if (typeof a === "string" || typeof b === "string") {
    if (typeof a !== "string" || typeof b !== "string") throw new __Mixed("+ on " + typeof a + " and " + typeof b);
    return a + b;
  }
  return __same(a, b, "+") ? __chk(a + b, t) : __fl(a + b, t); }
function __sub(a, b, t) { return __same(a, b, "-") ? __chk(a - b, t) : __fl(a - b, t); }
function __mul(a, b, t) { return __same(a, b, "*") ? __chk(a * b, t) : __fl(a * b, t); }
function __div(a, b, t) {
  if (__same(a, b, "/")) throw new __Mixed("/ on an integer type");
  return __fl(a / b, t);
}
function __rem(a, b, t) {
  if (typeof a === "number" && typeof b === "number") return __fl(a % b, t);
  __int(a, b, "%");
  if (b === 0n) __trap("division by zero");
  return a % b;
}
function __typeof(x) {
  const t = typeof x;
  return t === "bigint" ? "number" : t;
}
function __real(x) { return typeof x === "bigint" ? __wide(x) : x; }
function __pow(a, b, t) { return __fl(__real(a) ** __real(b), t); }
function __number_text(o, m, args, t) {
  if (typeof o !== "number" && typeof o !== "bigint") return o[m](...args);
  if (args.some((a) => typeof a !== "bigint")) throw new __Mixed(m + " of " + args);
  const [count] = args.map(Number);
  const past = m === "toString" && count !== undefined && count !== 10 && Number.isFinite(o) && Math.abs(o) >= 2 ** 53;
  if (past && count >= 2 && count <= 36) return BigInt(o).toString(count);
  if (m === "toString") return count === undefined && t === "f32" ? __f32s(o) : o.toString(count);
  if (count !== undefined) return __real(o)[m](count);
  const text = t === "f32" ? __f32s(o) : String(o);
  if (typeof o === "number") {
    const digits = text.replace(/e.*/, "").replace(/[-.]/g, "").replace(/^0+/, "").replace(/0+$/, "").length;
    return t === "f32" && Number.isFinite(o) ? o.toExponential(Math.max(digits, 1) - 1) : o.toExponential();
  }
  const [, sign, first, rest] = /^(-?)(.)(.*)$/.exec(text);
  const kept = rest.replace(/0+$/, "");
  return sign + first + (kept === "" ? "" : ".") + kept + "e+" + rest.length;
}
function __count(b, t) { if (b < 0n || b >= BigInt(__BITS[t ?? "i64"])) __trap("shift count out of range"); }
function __shl(a, b, t) { __int(a, b, "<<"); __count(b, t); return __chk(a << b, t); }
function __shr(a, b, t) { __int(a, b, ">>"); __count(b, t); return a >> b; }
function __and(a, b) { __int(a, b, "&"); return a & b; }
function __or(a, b) { __int(a, b, "|"); return a | b; }
function __xor(a, b) { __int(a, b, "^"); return a ^ b; }
function __not(a, t) { __int(a, 0n, "~"); return (t ?? "i64")[0] === "u" ? __hi(t) ^ a : ~a; }
function __each_value(x, f) {
  const o = Object.create(Object.getPrototypeOf(x));
  for (const [k, v] of Object.entries(x)) o[k] = f(v);
  return o;
}
function __loose(x) {
  if (typeof x === "bigint") return __wide(x);
  if (x === null || typeof x !== "object" || !Object.values(x).some((v) => typeof v === "bigint")) return x;
  return Array.isArray(x) ? new Proxy(x, { get: (xs, k) => __real(xs[k]) }) : __each_value(x, __real);
}
function __wide(x, ...fields) {
  if (x instanceof Promise) return x.then((v) => __wide(v, ...fields));
  if (fields.length > 0) {
    const o = { ...x };
    for (const f of fields) if (o[f] !== undefined) o[f] = __wide(o[f]);
    return o;
  }
  if (Array.isArray(x)) return x.map((e) => __wide(e));
  if (x === null || x === undefined) return x;
  if (typeof x === "object" && !(x instanceof __Dec)) return __each_value(x, __wide);
  if (typeof x !== "bigint") throw new __Mixed("a " + typeof x + " as a whole number");
  if (x > 2n ** 53n || x < -(2n ** 53n)) __trap("a whole number past 2^53 as a number");
  return Number(x);
}
function __pass(f, at, gives) {
  return (...args) => {
    for (const i of at) if (i < args.length && args[i] !== null && args[i] !== undefined) args[i] = __wide(args[i]);
    const r = f(...args);
    return gives ? __wide(r) : r;
  };
}
function __most(xs, t, m, pick) {
  if (t === "f64" || t === "f32") return Math[m](...xs.map((x) => (typeof x === "bigint" ? __wide(x) : x)));
  if (xs.length === 0) __trap("no value to pick");
  return xs.reduce((a, b) => (__same(a, b, m) ? pick(a, b) : Math[m](a, b)));
}
const __number = {
  isNaN: (x) => Number.isNaN(x),
  isFinite: (x) => typeof x === "bigint" || Number.isFinite(x),
  isInteger: (x) => typeof x === "bigint" || Number.isInteger(x),
  isSafeInteger: (x) => (typeof x === "bigint" ? Number.isSafeInteger(Number(x)) : Number.isSafeInteger(x)),
};
const __text = {
  fromCharCode: (...units) => {
    if (units.some((u) => u < 0n || u > 0xffffn)) __trap("not a UTF-16 unit");
    return __whole(String.fromCharCode(...units.map(Number)));
  },
  fromCodePoint: (...codes) => {
    if (codes.some((c) => c < 0n || c > 0x10ffffn)) __trap("not a character");
    return codes.map((c) => __whole(String.fromCodePoint(Number(c)))).join("");
  },
};
const __math = {
  min: (xs, t) => __most(xs, t, "min", (a, b) => (b < a ? b : a)),
  max: (xs, t) => __most(xs, t, "max", (a, b) => (b > a ? b : a)),
  sign: (x) => (typeof x === "bigint" ? (x > 0n ? 1n : x < 0n ? -1n : 0n) : Math.sign(x)),
  abs: (x, t) => (typeof x === "bigint" ? __chk(x < 0n ? -x : x, t) : Math.abs(x)),
};
let __said = [];
function __shown(x) { return String(x ?? null); }
const console = {};
for (const level of ["log", "info", "warn", "error", "debug"]) {
  console[level] = (...xs) => { if (!__stopped) __said.push(level + ": " + xs.join(" ")); };
}
const __raw = new WeakMap();
const __REAL = ["total", "hoursInDay"];
function __undated(x, big) {
  if (typeof x === "bigint") return big ? x : Number(x);
  if (x === null) return undefined;
  if (typeof x !== "object") return x;
  if (__raw.has(x)) return __raw.get(x);
  return Object.fromEntries(Object.entries(x).map(([k, v]) => [k, __undated(v)]).filter(([, v]) => v !== undefined));
}
function __dated(x, name) {
  if (typeof x === "number" && !__REAL.includes(name)) return BigInt(x);
  if (x === undefined) return null;
  if (typeof x !== "object" || x === null) return x;
  const made = new Proxy(x, {
    get(_, key) {
      if (key === Symbol.toPrimitive) return () => x.toString();
      const v = x[key];
      return typeof v === "function" ? (...args) => __timed(() => v.apply(x, args.map((a) => __undated(a))), key) : __dated(v, key);
    },
  });
  __raw.set(made, x);
  return made;
}
function __timed(f, name) {
  try {
    return __dated(f(), name);
  } catch (e) {
    if (e instanceof __Type && e.message.startsWith("No valid fields")) throw new __TypeError("\0");
    if (e instanceof __Range) throw new __RangeError("\0");
    throw e;
  }
}
function __dates(real, now, zone) {
  const out = {};
  for (const kind of ["PlainDate", "PlainTime", "PlainDateTime", "Instant", "ZonedDateTime", "Duration"]) {
    const nanos = kind === "Instant" || kind === "ZonedDateTime";
    out[kind] = new Proxy(function () {}, {
      get: (_, key) => (...args) =>
        __timed(() => real[kind][key](...args.map((a) => __undated(a, key === "fromEpochNanoseconds"))), key),
      construct: (_, args) => __timed(() => new real[kind](...args.map((a) => __undated(a, nanos)))),
    });
  }
  const instant = () => real.Instant.fromEpochNanoseconds(now);
  const there = (z) => instant().toZonedDateTimeISO(z ?? zone);
  out.Now = {
    timeZoneId: () => zone,
    instant: () => __dated(instant()),
    zonedDateTimeISO: (z) => __timed(() => there(z)),
    plainDateTimeISO: (z) => __timed(() => there(z).toPlainDateTime()),
    plainDateISO: (z) => __timed(() => there(z).toPlainDate()),
    plainTimeISO: (z) => __timed(() => there(z).toPlainTime()),
  };
  return out;
}
const __object = {
  keys: Object.keys,
  values: Object.values,
  entries: Object.entries,
  hasOwn: Object.hasOwn,
  fromEntries: Object.fromEntries,
  groupBy: (xs, f) => Object.groupBy(xs, (x, i) => f(x, BigInt(i))),
};
function __there_in(x) {
  const o = { ...x };
  for (const k of Object.keys(o)) if (o[k] === undefined) delete o[k];
  return o;
}
const __gone = {};
function __cut(x) { if (x === null || x === undefined) throw __gone; return x; }
function __chain(f, there) {
  let x;
  try { x = f(); } catch (e) { if (e !== __gone) throw e; }
  return there ? __there(x) : x;
}
async function __chain_later(f, there) {
  let x;
  try { x = await f(); } catch (e) { if (e !== __gone) throw e; }
  return there ? __there(x) : x;
}
function __there(x) { if (x === null || x === undefined) __trap("a value marked ! is null"); return x; }
function __neg(a, t) {
  if (typeof a === "bigint") return __chk(-a, t);
  if (typeof a === "number") return -a;
  throw new __Mixed("- on " + typeof a);
}
function __inc(a, t) { return typeof a === "bigint" ? __chk(a + 1n, t) : __add(a, 1, t); }
function __dec(a, t) { return typeof a === "bigint" ? __chk(a - 1n, t) : __sub(a, 1, t); }
function __f32s(x) {
  if (!Number.isFinite(x) || x === 0) return String(x);
  for (let p = 1; p < 9; p++) {
    const s = x.toPrecision(p);
    if (__nearF32(s) === x) return String(Number(s));
  }
  return String(Number(x.toPrecision(9)));
}
function __bigF32(v) {
  const a = v < 0n ? -v : v;
  if (a < 2n ** 53n) return Math.fround(Number(v));
  const sh = BigInt(a.toString(2).length - 24);
  let top = a >> sh;
  const rest = a - (top << sh);
  const half = 1n << (sh - 1n);
  if (rest > half || (rest === half && (top & 1n) === 1n)) top += 1n;
  const r = Number(top) * 2 ** Number(sh);
  return v < 0n ? -r : r;
}
function __toInt(x, t) {
  if (typeof x === "number") {
    if (Number.isNaN(x)) __trap("conversion of NaN");
    const w = Math.trunc(x);
    if (w < Number(__lo(t)) || w > Number(__hi(t)) || !Number.isFinite(w)) __trap("conversion out of range");
    const r = BigInt(w);
    if (r < __lo(t) || r > __hi(t)) __trap("conversion out of range");
    return r;
  }
  if (typeof x !== "bigint") throw new __Mixed("conversion of " + typeof x);
  if (x < __lo(t) || x > __hi(t)) __trap("conversion out of range");
  return x;
}
function toI8(x) { return __toInt(x, "i8"); }
function toI16(x) { return __toInt(x, "i16"); }
function toI32(x) { return __toInt(x, "i32"); }
function toI64(x) { return __toInt(x, "i64"); }
function toU8(x) { return __toInt(x, "u8"); }
function toU16(x) { return __toInt(x, "u16"); }
function toU32(x) { return __toInt(x, "u32"); }
function toU64(x) { return __toInt(x, "u64"); }
function toF32(x) {
  if (typeof x === "number") return Math.fround(x);
  if (typeof x !== "bigint") throw new __Mixed("toF32 of " + typeof x);
  return __bigF32(x);
}
function toF64(x) {
  if (typeof x === "number") return x;
  if (typeof x !== "bigint") throw new __Mixed("toF64 of " + typeof x);
  return Number(x);
}
function __order(r) { return typeof r === "bigint" ? (r > 0n ? 1 : r < 0n ? -1 : 0) : r; }
function __len(a) {
  return typeof a === "string" || Array.isArray(a) ? BigInt(a.length) : a.length;
}
function __arr(o, m, args) {
  if (typeof o === "string") return __str(o, m, args);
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
    case "reduce": case "reduceRight": {
      const step = (a, x, i) => f(a, x, BigInt(i));
      if (args.length > 1) return o[m](step, args[1]);
      if (o.length === 0) __trap("no first element to start with");
      return o[m](step);
    }
    case "sort": return args.length === 0 ? o.sort() : o.sort((a, b) => __order(f(a, b)));
    case "toSorted": return args.length === 0 ? o.toSorted() : o.toSorted((a, b) => __order(f(a, b)));
    case "at": return __none(o.at(Number(f)));
    case "push": return BigInt(o.push(...args));
    case "pop": return __none(o.pop());
    case "shift": return __none(o.shift());
    case "unshift": return BigInt(o.unshift(...args));
    case "splice": case "toSpliced": {
      const [start, count, ...more] = args;
      return args.length === 1 ? o[m](Number(start)) : o[m](Number(start), Number(count), ...more);
    }
    case "with": {
      const at = Number(f);
      if (at >= o.length || at < -o.length) __trap("index out of range");
      return o.with(at, args[1]);
    }
    case "concat": return o.concat(...args);
    case "keys": return __numbered(o, (x, i) => i);
    case "values": return __numbered(o, (x) => x);
    case "entries": return __numbered(o, (x, i) => [i, x]);
    case "flat": return o.flat();
    case "flatMap": return o.flatMap(g);
    case "findLast": return __none(o.findLast(g));
    case "findLastIndex": return BigInt(o.findLastIndex(g));
  }
  throw new Error("no array method " + m);
}
const __Map = globalThis.Map;
const __Set = globalThis.Set;
class Map extends __Map {
  get(k) { return __none(super.get(k)); }
  get size() { return BigInt(super.size); }
  static groupBy(xs, f) { return new Map(__Map.groupBy(xs, (x, i) => f(x, BigInt(i)))); }
}
class Set extends __Set {
  get size() { return BigInt(super.size); }
  union(o) { return new Set(super.union(new __Set(o))); }
  intersection(o) { return new Set(super.intersection(new __Set(o))); }
  difference(o) { return new Set(super.difference(new __Set(o))); }
  symmetricDifference(o) { return new Set(super.symmetricDifference(new __Set(o))); }
  isSubsetOf(o) { return super.isSubsetOf(new __Set(o)); }
  isSupersetOf(o) { return super.isSupersetOf(new __Set(o)); }
  isDisjointFrom(o) { return super.isDisjointFrom(new __Set(o)); }
}
function* __numbered(xs, make) {
  for (let i = 0; i < xs.length; i++) yield make(xs[i], BigInt(i));
}
function __from(of, make) {
  if (typeof of === "string") return [...of];
  const walked = typeof of[Symbol.iterator] === "function";
  const xs = walked ? [...of] : Array.from({ length: Number(of.length) });
  return make === undefined ? [...xs] : xs.map((x, i) => make(x, BigInt(i)));
}
function __places(n) {
  if (n < 0n || n >= 1n << 32n) __trap("memory used up");
  return new Array(Number(n)).fill(null);
}
function __none(x) { return x === undefined ? null : x; }
function __half(s) {
  return typeof s === "string" && /[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/.test(s);
}
function __whole(s) {
  if (__half(s)) __trap("a string cannot hold half a character");
  return s;
}
class __Whole extends RegExp {
  exec(s) {
    if (this.sticky) return super.exec(s);
    const here = new RegExp(this.source, this.flags.replace("g", "") + "y");
    for (let i = this.global ? this.lastIndex : 0; i <= s.length; i += s.codePointAt(i) > 0xffff ? 2 : 1) {
      here.lastIndex = i;
      const m = here.exec(s);
      if (m === null) continue;
      if (this.global) this.lastIndex = here.lastIndex;
      return m;
    }
    if (this.global) this.lastIndex = 0;
    return null;
  }
}
function __pattern(p, s) {
  if (!/[\u{10000}-\u{10ffff}]/u.test(s) || (p.ignoreCase && !p.unicode)) return p;
  try {
    return new __Whole(p.source, p.unicode ? p.flags : p.flags + "u");
  } catch {
    return p;
  }
}
function __pread(text, flags = "") {
  try {
    return { ok: true, pattern: new RegExp(text, flags) };
  } catch {
    return { ok: false, error: text + " is not a pattern" };
  }
}
function __match(m) {
  if (m === null) return null;
  const out = Array.from(m, __none);
  out.index = BigInt(m.index);
  out.input = m.input;
  if (m.groups) out.groups = Object.fromEntries(Object.entries(m.groups).filter(([, v]) => v !== undefined));
  return out;
}
function __regex(s, m, p, args) {
  p = __pattern(p, s);
  if (m.endsWith("All") && !p.global) throw new __Error(m + " needs a pattern with the flag g, and this one is " + p);
  switch (m) {
    case "match": return p.global ? s.match(p) : __match(s.match(p));
    case "matchAll": return Array.from(s.matchAll(p), __match).values();
    case "search": return BigInt(s.search(p));
    case "split": {
      const parts = s.split(p, ...args.slice(1).map(Number));
      if (parts.includes(undefined)) throw new __Error("split puts what each group found in the list, and a group of this pattern found nothing");
      return parts;
    }
  }
  const to = args[1];
  if (typeof to !== "function") return s[m](p, () => to);
  return s[m](p, (...given) => {
    const named = typeof given[given.length - 1] === "object" ? [given.pop()] : [];
    const at = given.length - 2;
    const groups = named.map((g) => Object.fromEntries(Object.entries(g).filter(([, v]) => v !== undefined)));
    return to(...given.map((x, i) => (i === at ? BigInt(x) : __none(x))), ...groups);
  });
}
const __collate = new Intl.Collator("en").compare;
function __str(o, m, args) {
  if (m === "localeCompare") return BigInt(__collate(o.normalize("NFD"), args[0].normalize("NFD")));
  if (o instanceof RegExp && o.global && (m === "exec" || m === "test")) {
    throw new __Error(m + " takes a pattern without the flag g, and this one is " + o);
  }
  if (o instanceof RegExp && m === "exec") return __match(__pattern(o, args[0]).exec(args[0]));
  if (o instanceof RegExp && m === "test") return __pattern(o, args[0]).test(args[0]);
  if (typeof o === "string" && args[0] instanceof RegExp) return __regex(o, m, args[0], args);
  if (Array.isArray(o)) {
    switch (m) {
      case "includes": case "indexOf": case "lastIndexOf": case "fill": {
        const r = o[m](args[0], ...args.slice(1).map((a) => Number(a)));
        return typeof r === "number" ? BigInt(r) : r;
      }
      case "slice": return o.slice(...args.map((a) => Number(a)));
    }
  }
  if (typeof o === "number" && m === "toFixed") {
    const f = args[0];
    if (typeof f !== "bigint") throw new __Mixed("toFixed digits are " + typeof f);
    if (f < 0n || f > 28n) __trap("toFixed keeps 0 to 28 digits");
    return o.toFixed(Number(f));
  }
  if (typeof o !== "string" && !(Array.isArray(o) && m === "join")) return o[m](...args);
  if (m === "replace" || m === "replaceAll") {
    const [part, to] = args;
    return __whole(o[m](part, typeof to === "function" ? (found) => to(found) : () => to));
  }
  const r = o[m](...args.map((a) => (typeof a === "bigint" ? Number(a) : a)));
  if (r === undefined || Number.isNaN(r)) return null;
  if (Array.isArray(r)) return r.map(__whole);
  return typeof r === "number" ? BigInt(r) : __whole(r);
}
function __inRange(a, i) {
  if (typeof i !== "bigint") throw new __Mixed("index is " + typeof i);
  return i >= 0n && i < BigInt(a.length);
}
function __made(a) {
  const from = Object.getPrototypeOf(a);
  return from !== null && from !== Object.prototype;
}
function __name_of(a, i) {
  return typeof i === "bigint" && typeof a === "object" && !Array.isArray(a) ? String(i) : i;
}
function __get(a, i) {
  i = __name_of(a, i);
  if (typeof i === "string") return Object.hasOwn(a, i) || (__made(a) && i in a) ? a[i] : null;
  return __inRange(a, i) ? __whole(a[Number(i)]) : null;
}
function __set(a, i, v) {
  i = __name_of(a, i);
  if (typeof i === "string") {
    a[i] = v;
    return v;
  }
  if (!__inRange(a, i)) __trap("index out of range");
  a[Number(i)] = v;
  return v;
}
function __asks(a, i, op) {
  const now = __get(a, i);
  return op === "??=" ? now == null : op === "||=" ? !now : now;
}
function __set_when(f, a, i, op) {
  return __asks(a, i, op) ? __set(a, i, f()) : __get(a, i);
}
async function __set_when_later(f, a, i, op) {
  return __asks(a, i, op) ? __set(a, i, await f()) : __get(a, i);
}
function __at(a, i) {
  return {
    set v(x) {
      __set(a, i, x);
    },
  };
}
function __upd(a, i, f, before) {
  i = __name_of(a, i);
  if (typeof i !== "string" && !__inRange(a, i)) __trap("index out of range");
  const j = typeof i === "string" ? i : Number(i);
  const old = a[j];
  a[j] = f(old);
  return before ? old : a[j];
}
function __place(x) {
  if (!Number.isInteger(x) || x < -(2 ** 63) || x >= 2 ** 63) __trap("not a whole number");
  return BigInt(x);
}
function idiv(a, b, t) {
  __int(a, b, "idiv");
  if (b === 0n) __trap("division by zero");
  return __chk(a / b, t);
}
const __M96 = 2n ** 96n;
const __P10 = (k) => 10n ** BigInt(k);
class __Dec {
  constructor(m, s) {
    while ((m >= __M96 || m <= -__M96 || s > 28) && s > 0 && m % 10n === 0n) { m /= 10n; s -= 1; }
    if (m >= __M96 || m <= -__M96 || s > 28) __trap("decimal overflow");
    this.m = m;
    this.s = s;
  }
  static __al(a, b) {
    const s = Math.max(a.s, b.s);
    return [a.m * __P10(s - a.s), b.m * __P10(s - b.s), s];
  }
  add(b) {
    if (this.m === 0n) return b;
    if (b.m === 0n) return this;
    const [x, y, s] = __Dec.__al(this, b);
    return new __Dec(x + y, s);
  }
  sub(b) {
    if (this.m === 0n) return b.neg();
    if (b.m === 0n) return this;
    const [x, y, s] = __Dec.__al(this, b);
    return new __Dec(x - y, s);
  }
  mul(b) {
    if (this.m === 0n || b.m === 0n) return new __Dec(0n, 0);
    return new __Dec(this.m * b.m, this.s + b.s);
  }
  div(b) {
    if (b.m === 0n) __trap("decimal division by zero");
    if (this.m === 0n) return new __Dec(0n, 0);
    const neg = (this.m < 0n) !== (b.m < 0n);
    const n = this.m < 0n ? -this.m : this.m;
    const d = b.m < 0n ? -b.m : b.m;
    let sc = this.s - b.s;
    let q = n / d;
    let r = n % d;
    let flag = false;
    const up = (sticky) => {
      q += 1n;
      if (q >= __M96) over(sticky);
    };
    const over = (sticky) => {
      sc -= 1;
      if (sc < 0) __trap("decimal overflow");
      const x = q % 10n;
      q /= 10n;
      if (x > 5n || (x === 5n && (sticky || (q & 1n) === 1n))) q += 1n;
    };
    for (;;) {
      let p;
      if (r === 0n) {
        if (sc >= 0) break;
        p = Math.min(9, -sc);
      } else {
        flag = true;
        p = 0;
        if (sc !== 28) {
          const cap = Math.min(9, 28 - sc);
          while (p < cap && q * __P10(p + 1) < __M96) p += 1;
          if (p < 9 && p + sc < 0) __trap("decimal overflow");
        }
        if (p === 0) {
          if (2n * r > d || (2n * r === d && (q & 1n) === 1n)) up(true);
          break;
        }
      }
      sc += p;
      q *= __P10(p);
      if (q >= __M96) __trap("decimal overflow");
      const rs = r * __P10(p);
      q += rs / d;
      r = rs % d;
      if (q >= __M96) { over(r !== 0n); break; }
    }
    if (flag) {
      while ((q & 0xffffffffn) === 0n && sc >= 8 && q % 100000000n === 0n) { q /= 100000000n; sc -= 8; }
      if ((q & 15n) === 0n && sc >= 4 && q % 10000n === 0n) { q /= 10000n; sc -= 4; }
      if ((q & 3n) === 0n && sc >= 2 && q % 100n === 0n) { q /= 100n; sc -= 2; }
      if ((q & 1n) === 0n && sc >= 1 && q % 10n === 0n) { q /= 10n; sc -= 1; }
    }
    return new __Dec(neg ? -q : q, sc);
  }
  round(n) {
    __int(n, 0n, "round");
    if (n < 0n) __trap("round to a negative place");
    if (n >= BigInt(this.s)) return this;
    const k = __P10(this.s - Number(n));
    const a = this.m < 0n ? -this.m : this.m;
    let q = a / k;
    const r = a % k;
    if (2n * r > k || (2n * r === k && (q & 1n) === 1n)) q += 1n;
    return new __Dec(this.m < 0n ? -q : q, Number(n));
  }
  cmp(b) {
    const [x, y] = __Dec.__al(this, b);
    return x > y ? 1n : x < y ? -1n : 0n;
  }
  eq(b) { return this.cmp(b) === 0n; }
  lt(b) { return this.cmp(b) < 0n; }
  le(b) { return this.cmp(b) <= 0n; }
  gt(b) { return this.cmp(b) > 0n; }
  ge(b) { return this.cmp(b) >= 0n; }
  neg() { return new __Dec(-this.m, this.s); }
  abs() { return new __Dec(this.m < 0n ? -this.m : this.m, this.s); }
  toString() { return __Dec.__text(this.m, this.s); }
  toFixed(n) {
    __int(n, 0n, "toFixed");
    if (n < 0n || n > 28n) __trap("toFixed keeps 0 to 28 digits");
    const r = this.round(n);
    return __Dec.__text(r.m * __P10(Number(n) - r.s), Number(n));
  }
  static __text(m, s) {
    const a = String(m < 0n ? -m : m).padStart(s + 1, "0");
    const t = s === 0 ? a : a.slice(0, a.length - s) + "." + a.slice(a.length - s);
    return (m < 0n ? "-" : "") + t;
  }
}
function parseDecimal(t) {
  if (typeof t !== "string") throw new __Mixed("parseDecimal of " + typeof t);
  const g = /^(-?)([0-9]+)(?:\.([0-9]+))?$/.exec(t);
  if (g === null) return null;
  const f = g[3] ?? "";
  if (f.length > 28) return null;
  const m = BigInt(g[2] + f);
  if (m >= __M96) return null;
  return new __Dec(g[1] === "-" ? -m : m, f.length);
}
function decimal(t) {
  const d = parseDecimal(t);
  if (d === null) throw new __Mixed("decimal literal " + t);
  return d;
}
function __pint(t, radix = 10n) {
  if (typeof t !== "string") throw new __Mixed("parseI64 of " + typeof t);
  const by = BigInt(radix);
  if (by < 2n || by > 36n) __trap("base " + by);
  if (!/^[+-]?[0-9a-z]+$/i.test(t)) return null;
  const digits = [...t.replace(/^[+-]/, "")].map((c) => BigInt(parseInt(c, 36)));
  if (digits.some((d) => d >= by)) return null;
  const size = digits.reduce((v, d) => v * by + d, 0n);
  const v = t[0] === "-" ? -size : size;
  return v < __MIN || v > __MAX ? null : v;
}
function __plain(v) {
  const g = /^(\d)(?:\.(\d+))?e\+(\d+)$/.exec(String(Math.abs(v)));
  return g === null ? String(Math.abs(v)) : (g[1] + (g[2] ?? "")).padEnd(Number(g[3]) + 1, "0");
}
function __pnum(t) {
  if (typeof t !== "string") throw new __Mixed("parseF64 of " + typeof t);
  if (!/^[+-]?(?:[0-9]+\.?[0-9]*|\.[0-9]+)(?:[eE][+-]?[0-9]+)?$/.test(t)) return null;
  const v = Number(t);
  if (!Number.isFinite(v)) return null;
  const g = /^[+-]?0*([0-9]+)$/.exec(t);
  return g !== null && __plain(v) !== g[1] ? null : v;
}
function toUtf8(t) {
  if (typeof t !== "string") throw new __Mixed("toUtf8 of " + typeof t);
  return Array.from(new TextEncoder().encode(t), BigInt);
}
function parseUtf8(bytes) {
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(Uint8Array.from(bytes, Number));
  } catch {
    return null;
  }
}
function toBase64(bytes, how) {
  const plain = Buffer.from(bytes.map(Number)).toString("base64");
  const text = how?.alphabet === "base64url" ? plain.replaceAll("+", "-").replaceAll("/", "_") : plain;
  return how?.omitPadding ? text.replace(/=+$/, "") : text;
}
function parseBase64(t) {
  if (typeof t !== "string") throw new __Mixed("parseBase64 of " + typeof t);
  const text = t.replace(/[\t\n\f\r ]/g, "");
  if (!/^(?:[A-Za-z0-9+/]*|[A-Za-z0-9_-]*)={0,2}$/.test(text)) return null;
  const body = text.replace(/=+$/, "");
  if (body !== text && text.length % 4 !== 0) return null;
  const bytes = Buffer.from(body, "base64");
  const again = bytes.toString("base64url");
  return again === body.replaceAll("+", "-").replaceAll("/", "_") ? Array.from(bytes, BigInt) : null;
}
class __Unfit extends Error {}
function __unfit() { throw new __Unfit(); }
function __tree(text) {
  JSON.parse(text);
  const all = text.matchAll(/"(?:[^"\\]|\\.)*"|[\[\]{},:]|[^\s\[\]{},:"]+/g);
  const next = () => all.next().value[0];
  const quoted = (t) => (JSON.parse(t).isWellFormed() ? JSON.parse(t) : __unfit());
  const read = (t, deep) => {
    if (t[0] === '"') return { text: quoted(t) };
    if (t !== "{" && t !== "[") return { word: t };
    if (deep === 128) __unfit();
    const out = [];
    for (let u = next(); u !== "]" && u !== "}"; u = next()) {
      if (u === ",") u = next();
      const name = t === "{" ? quoted(u) : null;
      if (t === "{") next();
      const v = read(t === "{" ? next() : u, deep + 1);
      out.push(t === "{" ? [name, v] : v);
    }
    return t === "{" ? { fields: out } : { list: out };
  };
  return read(next(), 0);
}
function __shape(s) { while (typeof s === "function") s = s(); return s; }
function __part(s) { const [kind, keys, , of] = __shape(s); return [kind, keys, true, of]; }
function __exact(word) {
  const g = /^(-?)(\d+)(?:\.(\d+))?(?:[eE]([+-]?\d+))?$/.exec(word ?? "") ?? __unfit();
  const digits = g[2] + (g[3] ?? "");
  const more = Number(g[4] ?? 0);
  if (/^0+$/.test(digits)) return [0n, more === 0 ? (g[3] ?? "").length : 0];
  if (Math.abs(more) > 400) __unfit();
  const after = (g[3] ?? "").length - more;
  const n = BigInt(digits) * 10n ** BigInt(Math.max(-after, 0));
  return [g[1] === "-" ? -n : n, Math.max(after, 0)];
}
function __keys(s) {
  const [kind, a] = __shape(s);
  return kind === "either" ? a.flatMap(__keys) : kind === "is" ? [a] : kind === "among" ? a.map(String) : [];
}
function __formish(s) {
  const [kind, a] = __shape(s);
  return kind === "either" ? a.some(__formish) : kind === "form";
}
function __fields(x, shape) {
  if (x.fields === undefined) __unfit();
  const [kind, a, partial, of] = shape;
  const out = {};
  const put = (k, v) => Object.defineProperty(out, k, { value: v, writable: true, enumerable: true, configurable: true });
  if (kind === "object") {
    for (const [name, optional, how] of a) {
      const all = x.fields.filter(([k]) => k === name);
      if (all.length > 1 || (all.length === 0 && !optional)) __unfit();
      if (all.length === 1) put(name, __fit(all[0][1], how));
    }
    return out;
  }
  const open = a !== null && __formish(a);
  const keys = a === null || open || __shape(a)[0] === "text" ? null : __keys(a);
  for (const [k, v] of x.fields) {
    if (open ? !__formed(k, a) : keys !== null && !keys.includes(k)) continue;
    if (Object.hasOwn(out, k)) __unfit();
    put(k, __fit(v, of));
  }
  return keys === null || partial || keys.every((k) => Object.hasOwn(out, k)) ? out : __unfit();
}
function __told(all) {
  const objects = all.flatMap(function each(s) {
    const [kind, a] = __shape(s);
    return kind === "either" ? a.flatMap(each) : kind === "object" ? [a] : [];
  });
  const literal = (s) => {
    const [kind, a] = __shape(s);
    return kind === "is" || (kind === "either" && a.every(literal));
  };
  if (objects.length < 2) return null;
  const [first, ...rest] = objects.map((a) => a.filter(([, , how]) => literal(how)).map(([name]) => name));
  if (first.some((name) => rest.every((names) => names.includes(name)))) return null;
  const names = new Set(objects.flatMap((a) => a.map(([name]) => name)));
  const tells = (name) => objects.every((a) => !a.some(([n, optional]) => n === name && optional))
    && !objects.every((a) => a.some(([n]) => n === name));
  return [...names].filter(tells);
}
function __either(x, all) {
  const told = x.fields === undefined ? null : __told(all);
  const given = told?.filter((name) => x.fields.some(([k]) => k === name));
  for (const s of all) {
    const [kind, a] = __shape(s);
    if (given && kind === "object" && !given.every((name) => a.some(([n]) => n === name))) continue;
    try { return __fit(x, s); } catch (e) { if (!(e instanceof __Unfit)) throw e; }
  }
  return __unfit();
}
function __nearF32(word) {
  const [n, after] = __exact(word);
  const size = n < 0n ? -n : n;
  const f = Math.fround(Math.abs(Number(word)));
  if (!Number.isFinite(f)) return word[0] === "-" ? -f : f;
  const near = new Float32Array([f]);
  const bits = new Int32Array(near.buffer);
  const off = () => {
    const d = BigInt(near[0] * 2 ** 149) * 10n ** BigInt(after) - size * 2n ** 149n;
    return d < 0n ? -d : d;
  };
  let best = [off(), bits[0]];
  for (const at of [bits[0] - 1, bits[0] + 1]) {
    bits[0] = at;
    if (at < 0 || !Number.isFinite(near[0])) continue;
    const d = off();
    if (d < best[0] || (d === best[0] && at % 2 === 0)) best = [d, at];
  }
  bits[0] = best[1];
  return word[0] === "-" ? -near[0] : near[0];
}
function __single(word) {
  const f = __nearF32(word);
  const same = !/^-?\d+$/.test(word) || __plain(Number(__f32s(f))) === String(__exact(word)[0]).replace("-", "");
  return Number.isFinite(f) && same ? f : __unfit();
}
function __writtenAs(how) {
  const [kind, a, b] = __shape(how);
  const plain = (s) => String(s).replace(/[\\^$.*+?()[\]{}|\/]/g, "\\$&");
  const any = (all) => "(?:" + all.join("|") + ")";
  switch (kind) {
    case "text": return "[^]*";
    case "whole": return "-?[0-9]+";
    case "f64": return "(?:[+-]?(?:[0-9]+(?:\\.[0-9]*)?|\\.[0-9]+)(?:[eE][+-]?[0-9]+)?|NaN|-?Infinity)";
    case "flag": return any(["true", "false"]);
    case "is": return plain(a);
    case "among": return any(a.map(plain));
    case "either": return any(a.map(__writtenAs));
    case "form": return a.map((text, i) => plain(text) + (i < b.length ? __writtenAs(b[i]) : "")).join("");
    default: throw new Error("a text type has no part of the kind " + kind);
  }
}
function __formed(x, how) {
  return typeof x === "string" && new RegExp("^" + __writtenAs(how) + "$", "u").test(x);
}
function __fit(x, how) {
  const shape = __shape(how);
  const [kind, a, b] = shape;
  switch (kind) {
    case "text": return x.text ?? __unfit();
    case "form": return __formed(x.text, shape) ? x.text : __unfit();
    case "flag": return x.word === "true" || (x.word !== "false" && __unfit());
    case "null": return x.word === "null" ? null : __unfit();
    case "is": return (typeof a === "string" ? x.text === a : x.word === String(a)) ? a : __unfit();
    case "among": {
      const v = __fit(x, b);
      return a.includes(v) ? v : __unfit();
    }
    case "whole": {
      const [n, after] = __exact(x.word);
      const v = n / 10n ** BigInt(after);
      return v * 10n ** BigInt(after) === n && v >= __lo(a) && v <= __hi(a) ? v : __unfit();
    }
    case "f64": __exact(x.word?.replace(/[eE].*/, "")); return __pnum(x.word) ?? __unfit();
    case "f32": __exact(x.word?.replace(/[eE].*/, "")); return __single(x.word);
    case "decimal": {
      const [n, after] = __exact(x.word);
      const text = String(n < 0n ? -n : n).padStart(after + 1, "0");
      const whole = text.slice(0, text.length - after);
      return parseDecimal((n < 0n ? "-" : "") + whole + (after > 0 ? "." + text.slice(-after) : "")) ?? __unfit();
    }
    case "list": return (x.list ?? __unfit()).map((y) => __fit(y, a));
    case "tuple": return x.list?.length === a.length ? a.map((s, i) => __fit(x.list[i], s)) : __unfit();
    case "either": return __either(x, a);
    case "unknown":
      if (x.word === "null") return null;
      if (x.word === "true" || x.word === "false") return x.word === "true";
      if (x.word !== undefined) return __fit(x, ["f64"]);
      return x.text ?? __fit(x, x.list === undefined ? ["record", null, true, how] : ["list", how]);
    case "date":
      try { return a.from(x.text ?? __unfit()); } catch (e) {
        if (e instanceof __Error) return __unfit();
        throw e;
      }
    default: return __fields(x, shape);
  }
}
function __read_json(text, how) {
  try {
    return { ok: true, value: __fit(__tree(text), how) };
  } catch (e) {
    if (e instanceof __Unfit || e instanceof SyntaxError) return { ok: false, error: "line\0" };
    throw e;
  }
}
function __tag(how) {
  const [kind, a] = __shape(how);
  return kind === "is" || (kind === "either" && a.every((s) => __shape(s)[0] === "is"));
}
function __meant(x, all) {
  const shapes = all.map(__shape).flatMap((s) => (s[0] === "either" ? s[1].map(__shape) : [s]));
  if (x === null || x === undefined) return ["null"];
  const rest = shapes.filter(([kind]) => kind !== "null");
  const plain = typeof x === "object" && !Array.isArray(x) && !(x instanceof __Dec);
  const told = (plain && __told(all)?.filter((name) => name in x)) || [];
  return rest.find(([kind, a, b]) => {
    switch (kind) {
      case "is": return a === x;
      case "text": return typeof x === "string";
      case "form": return __formed(x, ["form", a, b]);
      case "flag": return typeof x === "boolean";
      case "list": case "tuple": return Array.isArray(x);
      case "date": case "record": return plain;
      case "object": break;
      default: return typeof x === "number" || typeof x === "bigint" || x instanceof __Dec;
    }
    return plain && told.every((name) => a.some(([n]) => n === name))
      && a.every(([name, optional, how]) => optional || (__tag(how) ? __is(x[name], how) : name in x));
  });
}
function __is(x, how) {
  const [kind, a, b] = __shape(how);
  const nothing = x === null || x === undefined;
  const plain = !nothing && typeof x === "object" && !Array.isArray(x) && !(x instanceof __Dec);
  const number = typeof x === "number" || typeof x === "bigint";
  switch (kind) {
    case "null": return nothing;
    case "unknown": return true;
    case "text": return typeof x === "string";
    case "form": return __formed(x, ["form", a, b]);
    case "flag": return typeof x === "boolean";
    case "is": return a === x;
    case "among": return number && a.some((v) => v == x);
    case "whole": return typeof x === "bigint";
    case "f64": case "f32": return number;
    case "decimal": return x instanceof __Dec;
    case "fn": return typeof x === "function";
    case "list": return Array.isArray(x);
    case "tuple": return Array.isArray(x) && x.length === a.length;
    case "class": case "date": return x instanceof a;
    case "either": return a.some((s) => __is(x, s));
    case "object": return plain && a.every(([name, optional, part]) =>
      __tag(part) ? __is(x[name], part) : optional || name in x);
    default: return plain;
  }
}
function __as(x, how) {
  if (!__is(x, how)) __trap("a value is not of the type that it was said to be");
  const kinds = __shape(how)[0] === "either" ? __shape(how)[1].map(__shape) : [__shape(how)];
  if (Array.isArray(x) && kinds[0][0] === "tuple") {
    const each = x.map((v, i) => __as(v, kinds[0][1][i]));
    return each.every((v, i) => v === x[i]) ? x : each;
  }
  const whole = kinds.some(([kind, a, b]) => kind === "whole" || (kind === "among" && b[0] === "whole"));
  const float = kinds.some(([kind]) => kind === "f64" || kind === "f32");
  if (typeof x === "number" && whole && !float) return BigInt(x);
  return typeof x === "bigint" && float && !whole ? __wide(x) : x;
}
function __json_text(x, how, space = "") {
  const gap = typeof space === "bigint" ? " ".repeat(Number(space < 0n ? 0n : space > 10n ? 10n : space)) : space.slice(0, 10);
  return __written(x, how, gap, "", 0);
}
function __found(x, how) {
  if (x === null || typeof x !== "object") return ["flag"];
  if (x instanceof __Dec) return ["decimal"];
  if (Array.isArray(x)) return ["list", how];
  if (Object.getPrototypeOf(x) === Object.prototype) return ["record", null, true, how];
  if (x[Symbol.toStringTag]?.startsWith("Temporal.")) return ["date"];
  throw new TypeError("an object of a class has no JSON text: write an object with the fields to keep");
}
function __written(x, how, gap, lead, deep) {
  let shape = __shape(how);
  if (shape[0] === "either") shape = __meant(x, shape[1]);
  if (shape[0] === "unknown") shape = __found(x, shape);
  const [kind, a, , of] = shape;
  const group = (open, parts, close) => {
    if (deep === 128) throw new __Error("the value is nested more than 128 deep, or it holds itself");
    const made = parts((v, s) => __written(v, s, gap, lead + gap, deep + 1));
    if (made.length === 0) return open + close;
    if (gap === "") return open + made.join(",") + close;
    return open + made.map((p) => "\n" + lead + gap + p).join(",") + "\n" + lead + close;
  };
  const named = (k, v) => JSON.stringify(k) + (gap === "" ? ":" : ": ") + v;
  switch (kind) {
    case "null": return "null";
    case "text": case "form": case "is": case "flag": case "f64": return JSON.stringify(x);
    case "f32": return Number.isFinite(x) ? __f32s(x === 0 ? 0 : x) : "null";
    case "whole": case "decimal": case "among": return String(x);
    case "date": return JSON.stringify(String(x));
    case "list": return group("[", (w) => x.map((v) => w(v, a)), "]");
    case "tuple": return group("[", (w) => x.map((v, i) => w(v, a[i])), "]");
    case "record": return group("{", (w) => Object.keys(x).map((k) => named(k, w(x[k], of))), "}");
    default: {
      const there = a.filter(([name, optional]) => !optional || (x[name] ?? null) !== null);
      return group("{", (w) => there.map(([name, , s]) => named(name, w(x[name], s))), "}");
    }
  }
}
function places(n) { __int(n, 0n, "places"); return n >= 0n && n <= 28n ? n : null; }
function toDecimal(n) { __int(n, 0n, "toDecimal"); return new __Dec(n, 0); }

function assert(c) { if (c !== true) { if (c !== false) throw new __Mixed("assert of " + typeof c); __trap("assert"); } }
function drop(x) {}
function __mod(a, m) { return ((a % m) + m) % m; }
function __num(k) { return __mod(k * 7919n + 13n, 1000003n); }
function __rate(r) { return 100n + __mod(r, 5n) * 17n; }
class __Item {
  constructor(k) { this.k = k; }
  price() { return __mod(this.k * 31n, 997n) - 100n; }
  stock() { return __mod(this.k, 7n); }
  apply(f) { return f(this.price()) ^ f(this.stock()); }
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
let __suspends = false;
let __open = [];
let __steps = 0;
function __answered(v) {
  if (!__suspends) return (async () => v())();
  return new Promise((ok, no) => {
    __open.push(() => { try { ok(v()); } catch (e) { no(e); } });
  });
}
function __answer_one() {
  const at = (__steps * 7 + 3) % __open.length;
  __steps += 1;
  __open.splice(at, 1)[0]();
}
function __together(begin) {
  return new Promise((ok, no) => {
    const calls = [];
    let first = null;
    const broke = (e) => {
      if (!(e instanceof __Error)) { __stopped = true; no(e); }
      first ??= { e };
    };
    try { begin(calls); } catch (e) { broke(e); }
    if (__stopped) { calls.forEach((c) => c.catch(broke)); return; }
    const gives = [];
    let left = calls.length;
    const ended = () => { if (first === null) ok(gives); else no(first.e); };
    const one = () => { left -= 1; if (left === 0) ended(); };
    calls.forEach((c, i) => c.then((v) => { gives[i] = v; one(); }, (e) => { broke(e); one(); }));
    if (left === 0) ended();
  });
}
function __all(fs) { return __together((calls) => { for (const f of fs) calls.push(f()); }); }
function __all_of(xs, f) {
  return __together((calls) => {
    const n = xs.length;
    for (let i = 0; i < n && i < xs.length; i++) calls.push(f(xs[i], BigInt(i)));
  });
}
function loadNum(k) { __int(k, 0n, "loadNum"); return __answered(() => __num(k)); }
function __refused(k) {
  const e = new __Error(k + " is refused");
  e.name = "Refused";
  throw e;
}
function __asked(k) { return __mod(k, 5n) === 3n ? __refused(k) : __num(k); }
function refuseNum(k) { __int(k, 0n, "refuseNum"); return __refused(k); }
function refuseLater(k) { __int(k, 0n, "refuseLater"); return __answered(() => __refused(k)); }
function askNum(k) { __int(k, 0n, "askNum"); return __asked(k); }
function askLater(k) { __int(k, 0n, "askLater"); return __answered(() => __asked(k)); }
function getRate(r) { __int(r, 0n, "getRate"); return __rate(r); }
function fetchRate(r) { __int(r, 0n, "fetchRate"); return __answered(() => __rate(r)); }
function getItem(k) { __int(k, 0n, "getItem"); return new __Item(k); }
function loadItem(k) { __int(k, 0n, "loadItem"); return __answered(() => new __Item(k)); }
function getOrder(k) { __int(k, 0n, "getOrder"); return new __Order(k); }
function fetchOrder(k) { __int(k, 0n, "fetchOrder"); return __answered(() => new __Order(k)); }
function getCustomer(k) { __int(k, 0n, "getCustomer"); return new __Customer(k); }
function fetchCustomer(k) { __int(k, 0n, "fetchCustomer"); return __answered(() => new __Customer(k)); }
function __copy(v) {
  if (Array.isArray(v)) return v.map(__copy);
  if (v instanceof Map) return new Map([...v].map(__copy));
  if (v instanceof Set) return new Set([...v].map(__copy));
  const plain = v !== null && typeof v === "object" ? Object.getPrototypeOf(v) : undefined;
  if (plain === Object.prototype || plain === null) {
    const o = Object.create(plain);
    for (const k of Object.keys(v)) o[k] = __copy(v[k]);
    return o;
  }
  return v;
}
class __Cell {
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
function loadRows(n) { return __answered(() => rows(n)); }
function total(rs) {
  let s = 0n;
  for (const r of rs) s = BigInt.asIntN(64, s + r.id + BigInt(r.name.length) + (r.done ? 100n : 0n));
  return s;
}
function half(k) { __int(k, 0n, "half"); return k % 2n === 0n ? k / 2n : null; }
function snap(v) { const f = Math.fround(v); return Math.fround(Math.floor(f * 4) / 4); }
function orZero(v) { return v === null ? 0n : v; }
function many(...rs) { return BigInt.asIntN(64, rs.reduce((s, r) => s + r.id, 0n)); }
function echoRows(rs) { return __copy(rs); }
function applyAt(f) { return f({ x: 3n, y: 4n }) ^ f({ x: -1n, y: 9n }); }
function specOf(f) {
  let s = 0n;
  for (const k of [1n, 2n]) {
    const st = f(k);
    s += st.size + BigInt(st.code.length) * 10n + (st.urgent ? 1000n : 0n) + (st.tag === null ? 7n : BigInt(st.tag.length) * 100n);
  }
  return s;
}
function cell(v) { return new __Cell(v); }
let __kept = [];
const __TEXTS = ["가나 abc", ""];
function applyNow(f) { return f(2n) ^ f(5n); }
function applyItem(k, f) { __int(k, 0n, "applyItem"); return f(new __Item(k)); }
function later(f) { __kept.push([f, []]); }
function laterWith(f) { __kept.push([f, [7n]]); }
function laterText(f) { __kept.push([f, []]); }
function laterVoid(f) { __kept.push([f, []]); }
function laterHear(f) { for (const t of __TEXTS) __kept.push([f, [t]]); }
function laterAsync(f) { __kept.push([f, []]); }
function laterAsyncWith(f) { __kept.push([f, [7n]]); }
function laterAsyncText(f) { __kept.push([f, []]); }
function laterAsyncVoid(f) { __kept.push([f, []]); }
function applyText(f) { let r = 0n; for (const t of __TEXTS) r ^= f(t); return r; }
const __LATER_MAX = 32;
function __later(from = 0, out = []) {
  for (let i = from; i < __kept.length && i < __LATER_MAX; i++) {
    const [f, args] = __kept[i];
    const before = __kept.length;
    __suspends = i % 2 === 0;
    __stopped = false;
    let v;
    try {
      v = f(...args);
    } catch (e) {
      __kept.length = before;
      out.push(__fail(e));
      continue;
    }
    if (v instanceof Promise) {
      const fail = async (e) => {
        __kept.length = before;
        const o = __fail(e);
        if (o.t === "trap") { __open = []; await __tick(); }
        return o;
      };
      return v.then(__out, fail).then((o) => {
        out.push(o);
        return __later(i + 1, out);
      });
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
  if (e instanceof __Error) return { t: "thrown", m: e.name + ": " + e.message };
  if (e instanceof __Trap) return { t: "trap", m: e.message };
  if (e instanceof __Range) return { t: "trap", m: e.message };
  return { t: "error", m: String(e && e.stack || e) };
}
function __invoke(f, args, suspends) {
  __stopped = false;
  __suspends = suspends;
  __open = [];
  __steps = 0;
  __kept = [];
  __said = [];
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

const NOW = 1772964123456789012n;
const ZONE = "America/New_York";
let temporal;

const tick = () => new Promise((ok) => setImmediate(ok));

async function answered(ctx, call) {
  let ended = false;
  const end = () => { ended = true; };
  Promise.resolve(call).then(end, end);
  await tick();
  let idle = 0;
  while (!ended) {
    if (vm.runInContext("__open.length", ctx) === 0) {
      idle += 1;
      if (idle > 8) throw new Error("waits for nothing");
    } else {
      idle = 0;
      vm.runInContext("__answer_one()", ctx, { timeout: 5000 });
    }
    await tick();
  }
  return call;
}

async function run(req) {
  const ctx = vm.createContext({ TextEncoder, TextDecoder, Buffer, __tick: tick });
  try {
    vm.runInContext(PRELUDE, ctx);
    if (req.js.includes("Temporal")) {
      temporal ??= new vm.Script(
        `(function (RangeError, TypeError) {${readFileSync(process.env.TSW_TEMPORAL, "utf8")}\n})(__Range, __Type)`,
      );
      temporal.runInContext(ctx);
      vm.runInContext(`globalThis.Temporal = __dates(Temporal, ${NOW}n, "${ZONE}")`, ctx);
    }
    vm.runInContext(req.js, ctx, { timeout: 5000 });
  } catch (e) {
    return { load: String(e && e.stack || e) };
  }
  const results = [];
  for (const c of req.calls) {
    ctx.__name = c.f;
    ctx.__args = c.args.map(arg);
    ctx.__waits = c.waits;
    let r;
    try {
      r = await answered(ctx, vm.runInContext("__invoke(__name, __args, __waits)", ctx, { timeout: 5000 }));
      r.said = vm.runInContext("__said", ctx);
    } catch (e) {
      const t = e?.code === "ERR_SCRIPT_EXECUTION_TIMEOUT" ? "slow" : "error";
      r = { t, m: String(e && e.message || e) };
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
