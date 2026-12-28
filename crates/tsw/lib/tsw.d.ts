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
declare function parseI64(s: string, radix?: number): i64 | null;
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

interface RangeError extends Error {}

interface RangeErrorConstructor extends ErrorConstructor {
  new (message?: string): RangeError;
  readonly prototype: RangeError;
}

declare const RangeError: RangeErrorConstructor;

interface TypeError extends Error {}

interface TypeErrorConstructor extends ErrorConstructor {
  new (message?: string): TypeError;
  readonly prototype: TypeError;
}

declare const TypeError: TypeErrorConstructor;

interface URIError extends Error {}

interface URIErrorConstructor extends ErrorConstructor {
  new (message?: string): URIError;
  readonly prototype: URIError;
}

declare const URIError: URIErrorConstructor;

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
  localeCompare(other: string): i64;
  replace(part: string, to: string | ((found: string) => string)): string;
  replaceAll(part: string, to: string | ((found: string) => string)): string;
  replace(pattern: RegExp, to: string | ((found: string, ...groups: any[]) => string)): string;
  replaceAll(pattern: RegExp, to: string | ((found: string, ...groups: any[]) => string)): string;
  match(pattern: RegExp): RegExpMatchArray | null;
  matchAll(pattern: RegExp): IterableIterator<RegExpExecArray>;
  search(pattern: RegExp): i64;
  slice(start?: i64, end?: i64): string;
  trim(): string;
  trimStart(): string;
  trimEnd(): string;
  split(separator: string | RegExp, limit?: i64): string[];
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
  includes(value: Readonly<T>, from?: i64): boolean;
  indexOf(value: Readonly<T>, from?: i64): i64;
  lastIndexOf(value: Readonly<T>, from?: i64): i64;
  slice(start?: i64, end?: i64): T[];
  keys(): IterableIterator<i64>;
  values(): IterableIterator<T>;
  entries(): IterableIterator<[i64, T]>;
  concat(...lists: (readonly T[])[]): T[];
  join(
    this: readonly (string | number | boolean | decimal | Error | { toString(): string })[],
    separator?: string,
  ): string;
  flat<U>(this: readonly (readonly U[])[]): U[];
  with(index: i64, value: T): T[];
  toSpliced(start: i64, count?: i64, ...items: T[]): T[];
  toReversed(): T[];
  toSorted(compare: (a: T, b: T) => i64): T[];
  toSorted(this: readonly string[]): T[];
  forEach(visit: (value: T, index: i64) => void): void;
  map<U>(change: (value: T, index: i64) => U): U[];
  flatMap<U>(change: (value: T, index: i64) => U | readonly U[]): U[];
  filter<U extends T>(keep: (value: T, index: i64) => value is U): U[];
  filter(keep: BooleanConstructor): NonNullable<T>[];
  filter(keep: (value: T, index: i64) => unknown): T[];
  some(test: (value: T, index: i64) => unknown): boolean;
  every(test: (value: T, index: i64) => unknown): boolean;
  find<U extends T>(test: (value: T, index: i64) => value is U): U | null;
  find(test: (value: T, index: i64) => unknown): T | null;
  findIndex(test: (value: T, index: i64) => unknown): i64;
  findLast(test: (value: T, index: i64) => unknown): T | null;
  findLastIndex(test: (value: T, index: i64) => unknown): i64;
  reduce(step: (total: T, value: T, index: i64) => T): T;
  reduce<U>(step: (total: U, value: T, index: i64) => U, start: U): U;
  reduceRight(step: (total: T, value: T, index: i64) => T): T;
  reduceRight<U>(step: (total: U, value: T, index: i64) => U, start: U): U;
}

interface Array<T> extends ReadonlyArray<T> {
  [index: number]: T;
  push(...values: T[]): i64;
  pop(): T | null;
  shift(): T | null;
  unshift(...values: T[]): i64;
  splice(start: i64, count?: i64, ...items: T[]): T[];
  fill<U>(this: (U | null)[], value: U): U[];
  fill(value: T, start?: i64, end?: i64): T[];
  reverse(): T[];
  sort(compare: (a: T, b: T) => i64): T[];
  sort(this: readonly string[]): T[];
}

interface RegExpExecArray extends Array<string> {
  readonly 0: string;
  readonly index: i64;
  readonly input: string;
  readonly groups?: { readonly [name: string]: string };
}

interface RegExpMatchArray extends RegExpExecArray {}

interface RegExp {
  readonly source: string;
  readonly flags: string;
  readonly global: boolean;
  readonly ignoreCase: boolean;
  readonly multiline: boolean;
  readonly dotAll: boolean;
  readonly unicode: boolean;
  readonly sticky: boolean;
  exec(text: string): RegExpExecArray | null;
  test(text: string): boolean;
  toString(): string;
}

declare function parseRegExp(
  text: string,
  flags?: string,
): { ok: true; pattern: RegExp } | { ok: false; error: string };

interface JSON {
  stringify(value: unknown, replacer?: null, space?: i64 | string): string;
}
declare const JSON: JSON;

declare function parseJson<T>(
  text: string,
): { ok: true; value: T } | { ok: false; error: string };

declare function toUtf8(text: string): u8[];
declare function parseUtf8(bytes: readonly u8[]): string | null;
declare function toBase64(
  bytes: readonly u8[],
  how?: { alphabet?: "base64" | "base64url"; omitPadding?: boolean },
): string;
declare function parseBase64(text: string): u8[] | null;

declare function encodeURIComponent(text: string): string;
declare function decodeURIComponent(text: string): string;

interface ArrayConstructor {
  new (length: i64): { fill<T>(value: T): T[] } & null[];
  new <T>(length: i64): (T | null)[];
  isArray(x: unknown): x is readonly unknown[];
  from<T>(values: Iterable<T>): T[];
  from<T, U>(values: Iterable<T>, change: (value: T, index: i64) => U): U[];
  from<U>(places: { length: i64 }, make: (nothing: unknown, index: i64) => U): U[];
}

declare const Array: ArrayConstructor;

interface ReadonlyMap<K, V> {
  readonly size: i64;
  [Symbol.iterator](): IterableIterator<[K, V]>;
  get(key: Readonly<K>): V | null;
  has(key: Readonly<K>): boolean;
  keys(): IterableIterator<K>;
  values(): IterableIterator<V>;
  entries(): IterableIterator<[K, V]>;
  forEach(visit: (value: V, key: K) => void): void;
}

interface Map<K, V> extends ReadonlyMap<K, V> {
  set(key: K, value: V): this;
  delete(key: Readonly<K>): boolean;
  clear(): void;
}

interface MapConstructor {
  [Symbol.hasInstance](x: unknown): x is ReadonlyMap<unknown, unknown>;
  new <K, V>(entries?: Iterable<readonly [K, V]>): Map<K, V>;
  groupBy<K, T>(values: readonly T[], key: (value: T, index: i64) => K): Map<K, T[]>;
}

declare const Map: MapConstructor;

interface ReadonlySet<T> {
  readonly size: i64;
  [Symbol.iterator](): IterableIterator<T>;
  has(value: Readonly<T>): boolean;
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
  delete(value: Readonly<T>): boolean;
  clear(): void;
}

interface SetConstructor {
  [Symbol.hasInstance](x: unknown): x is ReadonlySet<unknown>;
  new <T>(values?: Iterable<T>): Set<T>;
}

declare const Set: SetConstructor;

type Readonly<T> = { readonly [K in keyof T]: T[K] };
type Partial<T> = { [K in keyof T]?: T[K] };
type Required<T> = { [K in keyof T]-?: T[K] };
type Pick<T, K extends keyof T> = { [P in K]: T[P] };
type Omit<T, K extends keyof T> = Pick<T, Exclude<keyof T, K>>;
type Exclude<T, U> = T extends U ? never : T;
type Extract<T, U> = T extends U ? T : never;
type NonNullable<T> = T & {};
type Record<K extends string | number, V> = { [P in K]: V };

interface ObjectConstructor {
  keys<K extends string>(record: Readonly<Partial<Record<K, unknown>>>): K[];
  values<V>(record: Readonly<Partial<Record<string, V>>>): V[];
  values<K extends string, V>(record: Readonly<Partial<Record<K, V>>>): V[];
  entries<K extends string, V>(record: Readonly<Partial<Record<K, V>>>): [K, V][];
  hasOwn(record: object, key: string | number): boolean;
  fromEntries<K extends string | number, V>(
    entries: Iterable<readonly [K, V]>,
  ): {} extends Record<K, V> ? Record<K, V> : Partial<Record<K, V>>;
  groupBy<K extends string | number, T>(
    values: readonly T[],
    key: (value: T, index: i64) => K,
  ): Partial<Record<K, T[]>>;
}

declare const Object: ObjectConstructor;

interface BooleanConstructor {
  (value: unknown): boolean;
}

declare const Boolean: BooleanConstructor;

interface Boolean {
  toString(): string;
}
interface Object {}
interface Function {}
interface CallableFunction extends Function {}
interface NewableFunction extends Function {}
interface IArguments {}
interface Symbol {}

interface SymbolConstructor {
  readonly iterator: unique symbol;
  readonly hasInstance: unique symbol;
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

interface Generator<T, R = any, N = any> extends IterableIterator<T, R, N> {
  next(...args: [] | [N]): IteratorResult<T, R>;
  [Symbol.iterator](): Generator<T, R, N>;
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
  all<T extends readonly Promise<unknown>[] | []>(
    calls: T,
  ): Promise<{ -readonly [K in keyof T]: Awaited<T[K]> }>;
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

declare namespace Temporal {
  type DateUnit =
    | "year"
    | "years"
    | "month"
    | "months"
    | "week"
    | "weeks"
    | "day"
    | "days";
  type SecondUnit =
    | "second"
    | "seconds"
    | "millisecond"
    | "milliseconds"
    | "microsecond"
    | "microseconds"
    | "nanosecond"
    | "nanoseconds";
  type TimeUnit = "hour" | "hours" | "minute" | "minutes" | SecondUnit;
  type DayUnit = "day" | "days" | TimeUnit;
  type TextUnit = "minute" | "minutes" | SecondUnit;
  type Unit = DateUnit | TimeUnit;
  type RoundingMode =
    | "ceil"
    | "floor"
    | "expand"
    | "trunc"
    | "halfCeil"
    | "halfFloor"
    | "halfExpand"
    | "halfTrunc"
    | "halfEven";
  type Overflow = "constrain" | "reject";
  type Disambiguation = "compatible" | "earlier" | "later" | "reject";
  interface OverflowOptions {
    readonly overflow?: Overflow;
  }
  interface ZoneOptions {
    readonly disambiguation?: Disambiguation;
  }
  interface ZonedOptions {
    readonly overflow?: Overflow;
    readonly disambiguation?: Disambiguation;
    readonly offset?: "use" | "ignore" | "prefer" | "reject";
  }
  interface DateSteps {
    readonly largestUnit?: "auto" | DateUnit;
    readonly smallestUnit?: DateUnit;
    readonly roundingIncrement?: i64;
    readonly roundingMode?: RoundingMode;
  }
  interface TimeSteps {
    readonly largestUnit?: "auto" | TimeUnit;
    readonly smallestUnit?: TimeUnit;
    readonly roundingIncrement?: i64;
    readonly roundingMode?: RoundingMode;
  }
  interface Steps {
    readonly largestUnit?: "auto" | Unit;
    readonly smallestUnit?: Unit;
    readonly roundingIncrement?: i64;
    readonly roundingMode?: RoundingMode;
  }
  interface RoundOptions {
    readonly smallestUnit: TimeUnit;
    readonly roundingIncrement?: i64;
    readonly roundingMode?: RoundingMode;
  }
  interface RoundDayOptions {
    readonly smallestUnit: DayUnit;
    readonly roundingIncrement?: i64;
    readonly roundingMode?: RoundingMode;
  }
  interface TextOptions {
    readonly fractionalSecondDigits?: i64;
    readonly smallestUnit?: TextUnit;
    readonly roundingMode?: RoundingMode;
  }
  interface InstantText {
    readonly fractionalSecondDigits?: i64;
    readonly smallestUnit?: TextUnit;
    readonly roundingMode?: RoundingMode;
    readonly timeZone?: string;
  }
  interface ZonedText {
    readonly fractionalSecondDigits?: i64;
    readonly smallestUnit?: TextUnit;
    readonly roundingMode?: RoundingMode;
    readonly timeZoneName?: "auto" | "never" | "critical";
    readonly offset?: "auto" | "never";
  }
  interface DurationText {
    readonly fractionalSecondDigits?: i64;
    readonly smallestUnit?: SecondUnit;
    readonly roundingMode?: RoundingMode;
  }
  interface DateFields {
    readonly year: i64;
    readonly month: i64;
    readonly day: i64;
  }
  interface RelativeFields extends DateFields {}
  interface DateParts {
    readonly year?: i64;
    readonly month?: i64;
    readonly day?: i64;
  }
  interface TimeParts {
    readonly hour?: i64;
    readonly minute?: i64;
    readonly second?: i64;
    readonly millisecond?: i64;
    readonly microsecond?: i64;
    readonly nanosecond?: i64;
  }
  interface DateTimeFields extends DateFields, TimeParts {}
  interface DateTimeParts extends DateParts, TimeParts {}
  interface ZonedFields extends DateTimeFields {
    readonly timeZone: string;
    readonly offset?: string;
  }
  interface ZonedParts extends DateTimeParts {
    readonly offset?: string;
  }
  interface DurationParts {
    readonly years?: i64;
    readonly months?: i64;
    readonly weeks?: i64;
    readonly days?: i64;
    readonly hours?: i64;
    readonly minutes?: i64;
    readonly seconds?: i64;
    readonly milliseconds?: i64;
    readonly microseconds?: i64;
    readonly nanoseconds?: i64;
  }
  type PlainDateInput = PlainDate | PlainDateTime | ZonedDateTime | DateFields | string;
  type PlainTimeInput = PlainTime | PlainDateTime | ZonedDateTime | TimeParts | string;
  type PlainDateTimeInput = PlainDateTime | PlainDate | ZonedDateTime | DateTimeFields | string;
  type InstantInput = Instant | ZonedDateTime | string;
  type ZonedDateTimeInput = ZonedDateTime | ZonedFields | string;
  type DurationInput = Duration | DurationParts | string;
  interface ZoneAndTime {
    readonly timeZone: string;
    readonly plainTime?: PlainTimeInput;
  }
  interface RelativeOptions {
    readonly relativeTo?: PlainDate | PlainDateTime | ZonedDateTime | RelativeFields | string;
  }
  interface DurationRound extends RelativeOptions {
    readonly largestUnit?: "auto" | Unit;
    readonly smallestUnit?: Unit;
    readonly roundingIncrement?: i64;
    readonly roundingMode?: RoundingMode;
  }
  interface TotalOptions extends RelativeOptions {
    readonly unit: Unit;
  }
  class PlainDate {
    constructor(year: i64, month: i64, day: i64);
    static from(x: PlainDateInput, options?: OverflowOptions): PlainDate;
    static compare(a: PlainDateInput, b: PlainDateInput): i64;
    readonly year: i64;
    readonly month: i64;
    readonly day: i64;
    readonly monthCode: string;
    readonly dayOfWeek: i64;
    readonly dayOfYear: i64;
    readonly weekOfYear: i64;
    readonly yearOfWeek: i64;
    readonly daysInWeek: i64;
    readonly daysInMonth: i64;
    readonly daysInYear: i64;
    readonly monthsInYear: i64;
    readonly inLeapYear: boolean;
    with(parts: DateParts, options?: OverflowOptions): PlainDate;
    add(by: DurationInput, options?: OverflowOptions): PlainDate;
    subtract(by: DurationInput, options?: OverflowOptions): PlainDate;
    until(other: PlainDateInput, options?: DateSteps): Duration;
    since(other: PlainDateInput, options?: DateSteps): Duration;
    equals(other: PlainDateInput): boolean;
    toPlainDateTime(time?: PlainTimeInput): PlainDateTime;
    toZonedDateTime(zone: string | ZoneAndTime): ZonedDateTime;
    toString(): string;
    toJSON(): string;
  }
  class PlainTime {
    constructor(hour?: i64, minute?: i64, second?: i64, millisecond?: i64, microsecond?: i64, nanosecond?: i64);
    static from(x: PlainTimeInput, options?: OverflowOptions): PlainTime;
    static compare(a: PlainTimeInput, b: PlainTimeInput): i64;
    readonly hour: i64;
    readonly minute: i64;
    readonly second: i64;
    readonly millisecond: i64;
    readonly microsecond: i64;
    readonly nanosecond: i64;
    with(parts: TimeParts, options?: OverflowOptions): PlainTime;
    add(by: DurationInput): PlainTime;
    subtract(by: DurationInput): PlainTime;
    until(other: PlainTimeInput, options?: TimeSteps): Duration;
    since(other: PlainTimeInput, options?: TimeSteps): Duration;
    equals(other: PlainTimeInput): boolean;
    round(to: TimeUnit | RoundOptions): PlainTime;
    toString(options?: TextOptions): string;
    toJSON(): string;
  }
  class PlainDateTime {
    constructor(year: i64, month: i64, day: i64, hour?: i64, minute?: i64, second?: i64, millisecond?: i64, microsecond?: i64, nanosecond?: i64);
    static from(x: PlainDateTimeInput, options?: OverflowOptions): PlainDateTime;
    static compare(a: PlainDateTimeInput, b: PlainDateTimeInput): i64;
    readonly year: i64;
    readonly month: i64;
    readonly day: i64;
    readonly monthCode: string;
    readonly dayOfWeek: i64;
    readonly dayOfYear: i64;
    readonly weekOfYear: i64;
    readonly yearOfWeek: i64;
    readonly daysInWeek: i64;
    readonly daysInMonth: i64;
    readonly daysInYear: i64;
    readonly monthsInYear: i64;
    readonly inLeapYear: boolean;
    readonly hour: i64;
    readonly minute: i64;
    readonly second: i64;
    readonly millisecond: i64;
    readonly microsecond: i64;
    readonly nanosecond: i64;
    with(parts: DateTimeParts, options?: OverflowOptions): PlainDateTime;
    withPlainTime(time?: PlainTimeInput): PlainDateTime;
    add(by: DurationInput, options?: OverflowOptions): PlainDateTime;
    subtract(by: DurationInput, options?: OverflowOptions): PlainDateTime;
    until(other: PlainDateTimeInput, options?: Steps): Duration;
    since(other: PlainDateTimeInput, options?: Steps): Duration;
    equals(other: PlainDateTimeInput): boolean;
    round(to: DayUnit | RoundDayOptions): PlainDateTime;
    toPlainDate(): PlainDate;
    toPlainTime(): PlainTime;
    toZonedDateTime(zone: string, options?: ZoneOptions): ZonedDateTime;
    toString(options?: TextOptions): string;
    toJSON(): string;
  }
  class Instant {
    constructor(epochNanoseconds: i64);
    static from(x: InstantInput): Instant;
    static compare(a: InstantInput, b: InstantInput): i64;
    static fromEpochMilliseconds(n: i64): Instant;
    static fromEpochNanoseconds(n: i64): Instant;
    readonly epochMilliseconds: i64;
    readonly epochNanoseconds: i64;
    add(by: DurationInput): Instant;
    subtract(by: DurationInput): Instant;
    until(other: InstantInput, options?: TimeSteps): Duration;
    since(other: InstantInput, options?: TimeSteps): Duration;
    equals(other: InstantInput): boolean;
    round(to: TimeUnit | RoundOptions): Instant;
    toZonedDateTimeISO(zone: string): ZonedDateTime;
    toString(options?: InstantText): string;
    toJSON(): string;
  }
  class ZonedDateTime {
    constructor(epochNanoseconds: i64, zone: string);
    static from(x: ZonedDateTimeInput, options?: ZonedOptions): ZonedDateTime;
    static compare(a: ZonedDateTimeInput, b: ZonedDateTimeInput): i64;
    readonly year: i64;
    readonly month: i64;
    readonly day: i64;
    readonly monthCode: string;
    readonly dayOfWeek: i64;
    readonly dayOfYear: i64;
    readonly weekOfYear: i64;
    readonly yearOfWeek: i64;
    readonly daysInWeek: i64;
    readonly daysInMonth: i64;
    readonly daysInYear: i64;
    readonly monthsInYear: i64;
    readonly inLeapYear: boolean;
    readonly hour: i64;
    readonly minute: i64;
    readonly second: i64;
    readonly millisecond: i64;
    readonly microsecond: i64;
    readonly nanosecond: i64;
    readonly epochMilliseconds: i64;
    readonly epochNanoseconds: i64;
    readonly timeZoneId: string;
    readonly offset: string;
    readonly offsetNanoseconds: i64;
    readonly hoursInDay: number;
    with(parts: ZonedParts, options?: ZonedOptions): ZonedDateTime;
    withPlainTime(time?: PlainTimeInput): ZonedDateTime;
    withTimeZone(zone: string): ZonedDateTime;
    add(by: DurationInput, options?: OverflowOptions): ZonedDateTime;
    subtract(by: DurationInput, options?: OverflowOptions): ZonedDateTime;
    until(other: ZonedDateTimeInput, options?: Steps): Duration;
    since(other: ZonedDateTimeInput, options?: Steps): Duration;
    equals(other: ZonedDateTimeInput): boolean;
    round(to: DayUnit | RoundDayOptions): ZonedDateTime;
    startOfDay(): ZonedDateTime;
    getTimeZoneTransition(to: "next" | "previous" | { direction: "next" | "previous" }): ZonedDateTime | null;
    toInstant(): Instant;
    toPlainDate(): PlainDate;
    toPlainTime(): PlainTime;
    toPlainDateTime(): PlainDateTime;
    toString(options?: ZonedText): string;
    toJSON(): string;
  }
  class Duration {
    constructor(
      years?: i64,
      months?: i64,
      weeks?: i64,
      days?: i64,
      hours?: i64,
      minutes?: i64,
      seconds?: i64,
      milliseconds?: i64,
      microseconds?: i64,
      nanoseconds?: i64,
    );
    static from(x: DurationInput): Duration;
    static compare(a: DurationInput, b: DurationInput, options?: RelativeOptions): i64;
    readonly years: i64;
    readonly months: i64;
    readonly weeks: i64;
    readonly days: i64;
    readonly hours: i64;
    readonly minutes: i64;
    readonly seconds: i64;
    readonly milliseconds: i64;
    readonly microseconds: i64;
    readonly nanoseconds: i64;
    readonly sign: i64;
    readonly blank: boolean;
    with(parts: DurationParts): Duration;
    negated(): Duration;
    abs(): Duration;
    add(by: DurationInput): Duration;
    subtract(by: DurationInput): Duration;
    round(to: Unit | DurationRound): Duration;
    total(of: Unit | TotalOptions): number;
    toString(options?: DurationText): string;
    toJSON(): string;
  }
  namespace Now {
    function instant(): Instant;
    function timeZoneId(): string;
    function zonedDateTimeISO(zone?: string): ZonedDateTime;
    function plainDateTimeISO(zone?: string): PlainDateTime;
    function plainDateISO(zone?: string): PlainDate;
    function plainTimeISO(zone?: string): PlainTime;
  }
}
