type i8 = number;
type i16 = number;
type i32 = number;
type i64 = number;
type u8 = number;
type u16 = number;
type u32 = number;
type u64 = number;
type f32 = number;
type f64 = number;

declare function toI8(x: number): i8;
declare function toI16(x: number): i16;
declare function toI32(x: number): i32;
declare function toI64(x: number): i64;
declare function toU8(x: number): u8;
declare function toU16(x: number): u16;
declare function toU32(x: number): u32;
declare function toU64(x: number): u64;
declare function toF32(x: number): f32;
declare function toF64(x: number): f64;

declare function idiv(a: number, b: number): number;
declare function parseI64(s: string): i64 | null;
declare function parseF64(s: string): f64 | null;

declare function assert(condition: boolean): asserts condition;

interface StringConstructor {
  (value: unknown): string;
  fromCharCode(...units: i64[]): string;
  fromCodePoint(...codes: i64[]): string;
}

declare const String: StringConstructor;

interface Error {
  name: string;
  message: string;
}

interface ErrorConstructor {
  new (message?: string): Error;
  readonly prototype: Error;
}

declare const Error: ErrorConstructor;

declare function drop(resource: object): void;

declare const placesBrand: unique symbol;

interface Places {
  readonly [placesBrand]: true;
}

declare function places(n: i64): Places | null;

interface decimal {
  add(other: decimal): decimal;
  sub(other: decimal): decimal;
  mul(other: decimal): decimal;
  div(other: decimal): decimal;
  round(digits: i64): decimal;
  neg(): decimal;
  abs(): decimal;
  cmp(other: decimal): i64;
  eq(other: decimal): boolean;
  lt(other: decimal): boolean;
  le(other: decimal): boolean;
  gt(other: decimal): boolean;
  ge(other: decimal): boolean;
  toString(): string;
  toFixed(digits: number | Places): string;
}

declare function decimal(s: string): decimal;
declare function parseDecimal(s: string): decimal | null;
declare function toDecimal(n: i64): decimal;

interface Math {
  sqrt(x: number): number;
  floor(x: number): number;
  ceil(x: number): number;
  trunc(x: number): number;
  round(x: number): number;
  abs(x: number): number;
  sign(x: number): number;
  min(...values: number[]): number;
  max(...values: number[]): number;
  acos(x: number): number;
  acosh(x: number): number;
  asin(x: number): number;
  asinh(x: number): number;
  atan(x: number): number;
  atanh(x: number): number;
  cbrt(x: number): number;
  cos(x: number): number;
  cosh(x: number): number;
  exp(x: number): number;
  expm1(x: number): number;
  log(x: number): number;
  log10(x: number): number;
  log1p(x: number): number;
  log2(x: number): number;
  sin(x: number): number;
  sinh(x: number): number;
  tan(x: number): number;
  tanh(x: number): number;
  atan2(y: number, x: number): number;
  hypot(...sides: number[]): number;
  pow(base: number, power: number): number;
  readonly PI: number;
  readonly E: number;
  readonly LN2: number;
  readonly LN10: number;
  readonly LOG2E: number;
  readonly LOG10E: number;
  readonly SQRT2: number;
  readonly SQRT1_2: number;
}

declare const Math: Math;

interface Number {
  toExponential(digits?: i64): string;
  toFixed(digits: number | Places): string;
  toPrecision(digits: i64): string;
  toString(base?: i64): string;
}

interface NumberConstructor {
  isFinite(x: number): boolean;
  isInteger(x: number): boolean;
  isNaN(x: number): boolean;
  isSafeInteger(x: number): boolean;
  readonly EPSILON: number;
  readonly MAX_SAFE_INTEGER: number;
  readonly MIN_SAFE_INTEGER: number;
  readonly MAX_VALUE: number;
  readonly MIN_VALUE: number;
  readonly NaN: number;
  readonly POSITIVE_INFINITY: number;
  readonly NEGATIVE_INFINITY: number;
}

declare const Number: NumberConstructor;
declare const Infinity: number;
declare const NaN: number;

interface String {
  readonly length: i64;
  readonly [index: number]: string;
  [Symbol.iterator](): IterableIterator<string>;
  at(index: i64): string | null;
  charAt(index?: i64): string;
  charCodeAt(index?: i64): i64 | null;
  codePointAt(index?: i64): i64 | null;
  concat(...parts: string[]): string;
  includes(part: string, from?: i64): boolean;
  startsWith(part: string, from?: i64): boolean;
  endsWith(part: string, end?: i64): boolean;
  indexOf(part: string, from?: i64): i64;
  lastIndexOf(part: string, from?: i64): i64;
  replace(part: string, to: string | ((found: string) => string)): string;
  replaceAll(part: string, to: string | ((found: string) => string)): string;
  slice(start?: i64, end?: i64): string;
  trim(): string;
  trimStart(): string;
  trimEnd(): string;
  split(separator: string, limit?: i64): string[];
  padStart(length: i64, fill?: string): string;
  padEnd(length: i64, fill?: string): string;
  repeat(count: i64): string;
  toLowerCase(): string;
  toString(): string;
  toUpperCase(): string;
}

interface ReadonlyArray<T> {
  readonly length: i64;
  readonly [index: number]: T;
  [Symbol.iterator](): IterableIterator<T>;
  at(index: i64): T | null;
  includes(value: T, from?: i64): boolean;
  indexOf(value: T, from?: i64): i64;
  lastIndexOf(value: T, from?: i64): i64;
  slice(start?: i64, end?: i64): T[];
  keys(): IterableIterator<i64>;
  values(): IterableIterator<T>;
  entries(): IterableIterator<[i64, T]>;
  concat(...lists: (readonly T[])[]): T[];
  join(this: readonly (string | number | boolean | decimal)[], separator?: string): string;
  flat<U>(this: readonly (readonly U[])[]): U[];
  with(index: i64, value: T): T[];
  toSpliced(start: i64, count?: i64, ...items: T[]): T[];
  toReversed(): T[];
  toSorted(compare: (a: T, b: T) => i64): T[];
  forEach(visit: (value: T, index: i64) => void): void;
  map<U>(change: (value: T, index: i64) => U): U[];
  flatMap<U>(change: (value: T, index: i64) => readonly U[]): U[];
  filter(keep: (value: T, index: i64) => unknown): T[];
  some(test: (value: T, index: i64) => unknown): boolean;
  every(test: (value: T, index: i64) => unknown): boolean;
  find(test: (value: T, index: i64) => unknown): T | null;
  findIndex(test: (value: T, index: i64) => unknown): i64;
  findLast(test: (value: T, index: i64) => unknown): T | null;
  findLastIndex(test: (value: T, index: i64) => unknown): i64;
  reduce<U>(step: (total: U, value: T, index: i64) => U, start: U): U;
  reduceRight<U>(step: (total: U, value: T, index: i64) => U, start: U): U;
}

interface Array<T> extends ReadonlyArray<T> {
  [index: number]: T;
  push(...values: T[]): i64;
  pop(): T | null;
  shift(): T | null;
  unshift(...values: T[]): i64;
  splice(start: i64, count?: i64, ...items: T[]): T[];
  fill(value: T, start?: i64, end?: i64): T[];
  reverse(): T[];
  sort(compare: (a: T, b: T) => i64): T[];
}

interface ArrayConstructor {
  new (length: i64): { fill<T>(value: T): T[] };
  new <T>(length: i64): { fill(value: T): T[] };
  from<T>(values: Iterable<T>): T[];
  from<T, U>(values: Iterable<T>, change: (value: T, index: i64) => U): U[];
  from<U>(places: { length: i64 }, make: (nothing: unknown, index: i64) => U): U[];
}

declare const Array: ArrayConstructor;

interface ReadonlyMap<K, V> {
  readonly size: i64;
  [Symbol.iterator](): IterableIterator<[K, V]>;
  get(key: K): V | null;
  has(key: K): boolean;
  keys(): IterableIterator<K>;
  values(): IterableIterator<V>;
  entries(): IterableIterator<[K, V]>;
  forEach(visit: (value: V, key: K) => void): void;
}

interface Map<K, V> extends ReadonlyMap<K, V> {
  set(key: K, value: V): this;
  delete(key: K): boolean;
  clear(): void;
}

interface MapConstructor {
  new <K, V>(entries?: Iterable<readonly [K, V]>): Map<K, V>;
  groupBy<K, T>(values: readonly T[], key: (value: T, index: i64) => K): Map<K, T[]>;
}

declare const Map: MapConstructor;

interface ReadonlySet<T> {
  readonly size: i64;
  [Symbol.iterator](): IterableIterator<T>;
  has(value: T): boolean;
  keys(): IterableIterator<T>;
  values(): IterableIterator<T>;
  entries(): IterableIterator<[T, T]>;
  forEach(visit: (value: T, again: T) => void): void;
  union(other: ReadonlySet<T>): Set<T>;
  intersection(other: ReadonlySet<T>): Set<T>;
  difference(other: ReadonlySet<T>): Set<T>;
  symmetricDifference(other: ReadonlySet<T>): Set<T>;
  isSubsetOf(other: ReadonlySet<T>): boolean;
  isSupersetOf(other: ReadonlySet<T>): boolean;
  isDisjointFrom(other: ReadonlySet<T>): boolean;
}

interface Set<T> extends ReadonlySet<T> {
  add(value: T): this;
  delete(value: T): boolean;
  clear(): void;
}

interface SetConstructor {
  new <T>(values?: Iterable<T>): Set<T>;
}

declare const Set: SetConstructor;

type Readonly<T> = { readonly [K in keyof T]: T[K] };
type Partial<T> = { [K in keyof T]?: T[K] };
type Record<K extends string, V> = { [P in K]: V };

interface ObjectConstructor {
  keys<K extends string>(record: Readonly<Partial<Record<K, unknown>>>): K[];
  values<V>(record: Readonly<Partial<Record<string, V>>>): V[];
  entries<K extends string, V>(record: Readonly<Partial<Record<K, V>>>): [K, V][];
  hasOwn(record: object, key: string): boolean;
  fromEntries<K extends string, V>(
    entries: Iterable<readonly [K, V]>,
  ): string extends K ? Record<string, V> : Partial<Record<K, V>>;
  groupBy<K extends string, T>(
    values: readonly T[],
    key: (value: T, index: i64) => K,
  ): Partial<Record<K, T[]>>;
}

declare const Object: ObjectConstructor;

interface Boolean {
  toString(): string;
}
interface Object {}
interface Function {}
interface CallableFunction extends Function {}
interface NewableFunction extends Function {}
interface IArguments {}
interface RegExp {}
interface Symbol {}

interface SymbolConstructor {
  readonly iterator: unique symbol;
}

declare const Symbol: SymbolConstructor;

interface IteratorYieldResult<T> {
  done?: false;
  value: T;
}

interface IteratorReturnResult<R> {
  done: true;
  value: R;
}

type IteratorResult<T, R = any> = IteratorYieldResult<T> | IteratorReturnResult<R>;

interface Iterator<T, R = any, N = any> {
  next(...args: [] | [N]): IteratorResult<T, R>;
}

interface Iterable<T, R = any, N = any> {
  [Symbol.iterator](): Iterator<T, R, N>;
}

interface IterableIterator<T, R = any, N = any> extends Iterator<T, R, N> {
  [Symbol.iterator](): IterableIterator<T, R, N>;
}

interface TemplateStringsArray extends ReadonlyArray<string> {}

interface PromiseLike<T> {
  then<A = T, B = never>(
    done?: ((value: T) => A | PromiseLike<A>) | null,
    failed?: ((reason: any) => B | PromiseLike<B>) | null,
  ): PromiseLike<A | B>;
}

interface Promise<T> extends PromiseLike<T> {}

interface PromiseConstructor {
  new <T>(
    run: (done: (value: T | PromiseLike<T>) => void, failed: (reason?: any) => void) => void,
  ): Promise<T>;
}

declare const Promise: PromiseConstructor;

type Awaited<T> = T extends null
  ? T
  : T extends object & { then(done: infer F, ...rest: infer _): any }
    ? F extends (value: infer V, ...rest: infer _) => any
      ? Awaited<V>
      : never
    : T;

declare namespace console {
  function debug(...data: unknown[]): void;
  function error(...data: unknown[]): void;
  function info(...data: unknown[]): void;
  function log(...data: unknown[]): void;
  function warn(...data: unknown[]): void;
}
