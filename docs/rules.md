# App language rules

The language is TypeScript with its own library, compiled straight to wasm.
A program is checked as `tsc --strict` checks it, with
`crates/tsw/lib/tsw.d.ts` in place of JavaScript's library, and the rules
below refuse more. Anything not listed here is rejected. Each rule below has an id, a short
reason, a program the compiler rejects and the fixed program it accepts. The
rule tests in `crates/harness/tests/rules.rs` compile every example in this
file: each `reject` block must fail with the message kept in
`tests/rules/<id>.txt`, and each `fix` and `example` block must compile and
give the same results as Node. A block whose lines start with `// file: name`
is a program in several files, and its first file is the main file.

Every error the compiler gives for a rule here carries the rule's id as its
code, and the code's link is the rule's heading in this file. A few rules are
one code shown in several places: their examples sit under a `####` heading
below the code's `###` heading, and their errors carry the code above.

## Types

- Numbers are the number types of WIT: the integers `i8`, `i16`, `i32`,
  `i64`, `u8`, `u16`, `u32` and `u64`, and the floats `f32` and `f64`.
  `number` is `f64`, as in TypeScript. Money is `decimal`, see
  [Decimals](#decimals). `boolean`. `string`, see [Strings](#strings).
- A number literal takes the type of its place: `let x: number = 0` and
  `x * 2` make `0` and `2` f64, and `const b: u8 = 200` makes `200` a `u8`.
  With no place to say, `const k = 2` is `i64`, and `1.5` is `f64`. A
  literal that does not fit its type is an error: `256` is not a `u8`, and
  `1.5` is not an integer. `0x1F`, `0o17` and `0b101` are integers like
  `31`, `_` may group digits, and `-9223372036854775808` is the smallest
  `i64`. A number does not start with `0` before other digits, as in `010`.
- A whole number becomes a `number` where it meets one: `price * count` with
  a `count` of `i64` is a `number`, and so are `n > 0.5`, `cond ? 1 : x` and
  an `i64` given to a `number` parameter, field or element. A whole number
  past 2^53, which a `number` cannot hold exactly, stops the program there
  instead of rounding. A `number` never becomes a whole number by itself, and
  no other two number types mix, see
  [`no-mixed-numbers`](#no-mixed-numbers).
- `/` always gives a `number`, as in TypeScript: `1 / 2` is `0.5`. `idiv(a,
  b)` divides whole numbers and drops the rest.
- A variable, a list or an object whose numbers have no written type starts
  whole and becomes a `number` when a `number` is put into it: `let sum = 0`
  is one after `sum += 0.5`, and so are the elements of `const xs = [1, 2]`
  after `xs.push(2.5)` or when `xs` is given to a `number[]` parameter. It is
  that type from its first line.
- `toI8`, `toI16`, `toI32`, `toI64`, `toU8`, `toU16`, `toU32`, `toU64`,
  `toF32` and `toF64` convert any number to their type. A conversion to an integer type cuts a float
  toward zero and stops the program when the value is NaN or outside the
  type's range: `toU8(255.9)` is `255`, and `toU8(256)` and `toU8(-1)`
  stop. A conversion to `f32` rounds to the nearest `f32`, and one past its
  range gives infinity. `toF64` rounds a whole number past 2^53 to the
  nearest `f64`.
- On an integer type, `+ - *`, unary `-` and `<<` stop the program when the
  result is outside the type's range, and so does `idiv` of the smallest
  value of a signed type by `-1`. `<<` and `>>` take a shift count from 0 to
  one less than the type's bits and stop the program on any other; `>>` on
  an unsigned type shifts in zeros. `~` flips the bits within the type.
  `<<`, `>>`, `&`, `|`, `^` and `~` need a value whose integer type is
  written, see [`bits-need-a-type`](#bits-need-a-type). `idiv` is for integer
  types.
- `%` gives the rest of a division with the sign of the left side, exact, as
  JavaScript does: `-7 % 3` is `-1` and `7.5 % 2` is `1.5`. On an integer
  type `x % 0` stops the program, and on a float it is NaN.
- `f32` arithmetic rounds each result to the nearest `f32`, as
  `Math.fround` does in JavaScript.
- `Math.sqrt`, `Math.floor`, `Math.ceil`, `Math.trunc` and `Math.round` give
  a `number`, or an `f32` for an `f32`. `Math.abs`, `Math.min` and
  `Math.max` give the type of their numbers, so `Math.max(n, 0)` of an `i64`
  is an `i64`, and so does `Math.sign`. `Math.round` rounds as JavaScript
  does: a half goes up, so `-2.5` gives `-2`.
- `Math.min` and `Math.max` take one number or more, or a list with
  `Math.max(...xs)`. Of no numbers at all, `Math.max` gives `-Infinity` and
  `Math.min` `Infinity`, as in JavaScript; a list of an integer type cannot
  hold those, so an empty one stops the program. `Math.max(0, ...xs)` always
  has a number.
- A function of `Math` for one number, or for two as `Math.pow`, is a value too:
  `xs.map(Math.round)`, `const F = { floor: Math.floor }`. It takes and gives a
  `number`. `Number.isInteger` and the three beside it, `parseF64`,
  `encodeURIComponent` and `decodeURIComponent` are values the same way, see
  [`no-detached-method`](#no-detached-method).
- `Number.isInteger`, `Number.isSafeInteger`, `Number.isFinite` and
  `Number.isNaN` test a number.
- `x ** y` and `Math.pow(x, y)` give a `number`, also of two whole numbers,
  or an `f32` when a side is one. As in JavaScript, `1 ** NaN` and
  `1 ** Infinity` are NaN. In a module constant both sides are whole and so
  is the result, `const KIB = 2 ** 10`.
- `Math.exp`, `Math.expm1`, `Math.log`, `Math.log1p`, `Math.log2`,
  `Math.log10`, `Math.cbrt`, `Math.hypot`, `Math.sin`, `Math.cos`,
  `Math.tan`, `Math.asin`, `Math.acos`, `Math.atan`, `Math.atan2`,
  `Math.sinh`, `Math.cosh`, `Math.tanh`, `Math.asinh`, `Math.acosh` and
  `Math.atanh` give a `number`, or an `f32` for an `f32`. They are part of the
  module, so their last digit is the same on every engine; JavaScript leaves
  it open, and there it may differ. Angles are in radians. `Math.hypot` takes
  any count of numbers, or a list with `Math.hypot(...xs)`.
- There is no `Math.random`: a program gives the same result for the same
  input. Ask a host function for a random number.
- `Infinity`, `NaN`, `Math.PI`, `Math.E`, `Math.LN2`, `Math.LN10`,
  `Math.LOG2E`, `Math.LOG10E`, `Math.SQRT2`, `Math.SQRT1_2`,
  `Number.EPSILON`, `Number.MAX_VALUE`, `Number.MIN_VALUE`,
  `Number.POSITIVE_INFINITY`, `Number.NEGATIVE_INFINITY` and `Number.NaN` are
  numbers. `Number.MAX_SAFE_INTEGER` and `Number.MIN_SAFE_INTEGER` are whole
  numbers, as if their digits were written there.
- `${x}` writes an integer in decimal and an `f64` as JavaScript does. An
  `f32` is written with the fewest digits that read back as the same `f32`,
  laid out as JavaScript lays out a number, so an `f32` of `0.1` is written
  `0.1`. `x.toString()` and `String(x)` are the same text.
- `x.toString(base)` writes a number in base 2 to 36 with the letters `a` to
  `z` after `9`: `(255).toString(16)` is `"ff"`. A fraction gets the fewest
  digits that tell it from the next `f64`, as in JavaScript. A whole part is
  exact at any size, where JavaScript's may be off past 2^53. Base 10 is
  `${x}`.
- `x.toPrecision(n)` writes `n` digits, from 1 to 100, and
  `x.toExponential(n)` one digit, the point and `n` more, from 0 to 100, with
  the power of ten; without `n`, `x.toExponential()` writes the digits that
  `${x}` would. Both round the exact value of `x` half up, as JavaScript does.
  A count or a base outside its range that is only known while running stops
  the program.
- `parseI64(s)` reads a whole number from a string and gives `i64 | null`,
  and `parseF64(s)` reads an `f64` and gives `f64 | null`. The whole string
  must be the number, with no spaces, so `"12abc"`, `" 1"`, `""`,
  `"Infinity"`, `"NaN"` and `"0x10"` give `null`. `parseI64` gives
  `null` outside the `i64` range. `parseF64` gives the `f64` nearest to the
  text, as JavaScript does, so what `${x}` writes reads back as `x`; it gives
  `null` past the largest `f64`, as in `"1e400"`, and for a whole number that
  an `f64` would change, as in `"9007199254740993"`, which `parseI64` reads.
  `parseI64(s, 16)` reads the digits of another base, from 2 to 36, with
  letters of either case and no `0x`, so `"ff"` is `255` and `"fg"` is `null`.
  JavaScript's `parseInt`, `parseFloat` and
  `Number` are not part of tsw, see [`strict-parse`](#strict-parse). Read
  money with `parseDecimal`, see [Decimals](#decimals).
- `x.toFixed(n)` writes a number with `n` digits after the point, as
  JavaScript does: it rounds the exact value of `x` half up, so
  `(1.005).toFixed(2)` gives `"1.00"`, because `1.005` is stored a little
  below it.
  `n` is from 0 to 28 (see [`to-fixed-digits`](#to-fixed-digits)), and every
  digit is exact: `(0.1).toFixed(20)` is `"0.10000000000000000555"`. A value of `1e21` or
  more is written as `${x}` would write it.
- Arrays: `T[]`. `a.push(x)`, `a.length`, `a[i]` gives `T | null`, so write
  `a[i] ?? 0`. An array of a number type keeps each element at its own size,
  so a `u8[]` holds one byte per element. An index and `a.length` are `i64`. `a[i] = x` and `a[i] += x` stop the program when `i` is out
  of range.
- A place in a list or a text and a count take a `number` too:
  `xs[Math.floor(n / 2)]`, `s.slice(0, x)`, `" ".repeat(x)` and
  `Array.from({ length: x }, f)`. One that is not a whole number, such as
  `1.5` or `NaN`, stops the program there, where JavaScript cuts it or finds
  nothing. Anywhere else a `number` becomes a whole one with `toI64`, see
  [`no-mixed-numbers`](#no-mixed-numbers).
- `xs.includes(x)` tells whether an array holds `x`, and `xs.indexOf(x)`
  gives its first position as `i64`, or `-1`; `xs.lastIndexOf(x)` gives the
  last. They compare as [`===`](#comparable-values) does, and `includes` finds
  `NaN` as JavaScript does. `xs.slice(start, end)` gives a copy of part of the array,
  with JavaScript's rules: a negative bound counts from the end, and a bound
  past either end stops there. `includes`, `indexOf` and `lastIndexOf` take
  the position to start from as JavaScript does. `xs.reverse()` turns the array around in place
  and gives it back; `xs.toReversed()` gives a reversed copy.
- `push(a, b)` and `unshift(a, b)` add at the end and at the start, and give
  the new length. `pop()`, `shift()`, `at(i)`, `find` and `findLast` give
  `T | null`, as `a[i]` does. `splice(start, count, a, b)` takes `count`
  elements out, puts others in and gives what it took; without `count` it
  takes all from `start`. `toSpliced`, `with(i, x)`, `concat(ys, zs)`, `flat()`
  and `flatMap` give new lists. `concat` takes lists, so one value is
  `concat([x])`, and `flat()` opens one level. The function given to `flatMap`
  gives a list or one value, `xs.flatMap((x) => (x > 0 ? x * 2 : []))` and
  `rows.flatMap((r) => r.note ?? [])`; one written `(x): T => ...` gives a list.
  A list that holds lists beside single values, `(string | string[])[]`, is
  opened with `xs.flatMap((x) => x)`.
- `new Array<T>(n)` is a list of `n` places that are `null` until they are
  set, a `(T | null)[]`. `new Array(n).fill(x)` is a list of `n` places that
  each hold `x`, a `T[]`, and
  `Array.from({ length: n }, (_, i) => ...)` calls the function for each place,
  an arrow or the name of a function,
  see [`new-array`](#new-array) and
  [`fill-shares-nothing`](#fill-shares-nothing). `Array.from(xs)` copies a
  list, and `Array.from(xs, f)` is `xs.map(f)`.
- `xs.join(", ")` writes a list of strings, numbers, decimals or booleans as
  one text, each element as a template writes it. Without a separator it
  puts `,` between them. Objects with a `toString` are written first,
  `xs.map(String).join()`.
- A method that calls a function for each element looks at the list again
  before each call. An element that the function took out is not visited,
  where JavaScript would pass `undefined` for some of them.
- `for (const x of xs)` visits the elements of an array in order, as
  JavaScript does: it reads the length before each step, so an element pushed
  inside the loop is visited too. `let x` gives a copy the body may change.
  Over a string it visits the characters, `"a😀"` in two steps, and
  `[...s]` and `Array.from(s)` make a list of them.
- Object types: `type P = { x: i64; y: i64 }`, made with `{ x: 1, y: 2 }`, see
  [Object types](#object-types).
- A union of string literals, `type Size = "small" | "large"`, see
  [String unions](#string-unions), and one of numbers, `1 | 2 | 3`, see
  [Number unions](#number-unions). A text of one form, `` `${number}px` ``, see
  [Text types](#text-types). A union of kinds, `string | number`, see
  [Unions of kinds](#unions-of-kinds).
- A type can be made from another one, `keyof T`, `T["name"]`, `typeof x`,
  `Partial<T>`, `Pick<T, "a">`, see
  [Types made from other types](#types-made-from-other-types).
- Copies: `[...xs, 4]` and `{ ...p, x: 3 }` make new values. `readonly T[]`
  and `Readonly<P>` are only read, see [Readonly values](#readonly-values).
- `null` stands for "no value", and `undefined` is not written. `T | null` is narrowed by `if (x !== null)`,
  `if (x)` or `x === y` with a `y` that is not `null`, or read with
  `x ?? fallback`. `p !== null ? p.n : null` is narrowed too, and
  gives `T | null` when one side is `null`. What `?.` gives and what `?:`
  leaves out is read with `??`, `!= null` or `if (x)`, see
  [Missing values](#missing-values).
- `x!` says that a `T | null` is not `null`. The program checks it, and stops
  there when it is `null`.
- A condition is a boolean, a number, a string or a value that may be `null`,
  with JavaScript's meaning: `0`, `""`, `false`, `NaN` and `null` are false.
  `a || b` and `a && b` give one of their sides, `!a` a boolean. What the
  function of `filter`, `some`, `every`, `find`, `findIndex`, `findLast` or
  `findLastIndex` returns is a condition too: `rows.filter((r) => r.name && r.size)`. A number or a string
  that may be `null` is not a condition, since a `0` or `""` that is there
  would count as missing, see [`zero-is-not-missing`](#zero-is-not-missing).
- `x ??= 1` sets `x` when it holds nothing, `x ||= 1` when it is false as a
  condition and `x &&= f(x)` when it is true. The right side runs only then,
  and `rows[next()].n ??= 1` calls `next` once.
- What a test says holds where TypeScript says it does: in the branch, after
  an `if` that leaves, round a loop, and inside an arrow function for a `let`
  that is not set again after it. It holds for variables, fields
  (`p.note`) and elements at a fixed place (`xs[0]`, or `xs[i]` with an `i` that
  never changes). A field or an element is read again at each use, and
  the program stops there when a call has changed it to something else.
- A value known to be one of some literals keeps them, as in TypeScript:
  after `if (s === "a")` a test `s === "b"` is an error, and so is
  `ys.push("c")` for `const ys = xs.map((x) => (x > 0 ? "a" : "b"))`. Write a type to
  allow more: `const ys: string[] = ...`.
- `T | null` is a type like any other: a field of an object type or a class,
  `type Item = { count: i64 | null; done: boolean | null }`, and an element
  of an array, `(i64 | null)[]`, for every `T`. `a[i]` of an
  `(i64 | null)[]` is `i64 | null`, `null` past the end as for any array.
- Every variable starts with a value: `let n: i64 = 0`.
- A program's memory can grow to the 4 GiB a WebAssembly memory holds. The
  host sets each app's limit when it starts the app, and a program that needs
  more stops. A size computed past 4 GiB stops the program too.
- Long code compiles. A long chain such as `a + b + c` or `x && y && z`
  compiles as a loop, and a long `+` chain of strings is joined in one step.
  The compiler takes code that has at most 10,000 operators, brackets and
  nested statements open at once, in each file of a program. `;` and `,` end a run, so many statements or
  a long array literal do not count, but one expression with more than 10,000
  operators does. Past that, the compiler says where and asks to split the
  code with `const` or a function.
  A `<` that starts an expression and is followed by `(`, as in `<(`, may be
  open at most 16 times at once: past that the parser would try too many
  readings, so the compiler stops first and asks to take the nested parts
  apart with `const`. A comparison such as `a < (b)` and a generic call such
  as `id<i64>(x)` do not count.
- Array types nest at most 64 levels (`i64[][]`). Keep deeper levels in a
  class with a field. A `type` name may stand for another type name, which may
  stand for another, at most 64 levels in a row, and never for itself.

### `int-division`

`/` gives a `number`, so its result does not go into a whole number by
itself. Integer division is spelled out, so that rounding is always visible.

```ts reject int-division
export function half(n: i64): i64 {
  return n / 2;
}
```

```ts fix int-division
export function half(n: i64): i64 {
  return idiv(n, 2);
}
```

```ts example
export function mean(xs: i64[]): number {
  let sum = 0;
  for (const x of xs) {
    sum += x;
  }
  return xs.length === 0 ? 0 : sum / xs.length;
}

export function three(): string {
  return `${mean([1, 2, 4])} ${1 / 2} ${idiv(7, 2)} ${7.5 % 2} ${-7 % 3}`;
}
```

### `no-mixed-numbers`

A `number` never becomes a whole number by itself, since that would drop the
part after the point. Convert it with `toI64`, or with the conversion to the
other type. A place in a list or a text and a count need no conversion, since
the program stops there when the `number` is not whole.

```ts reject no-mixed-numbers
export function count(x: number): i64 {
  const n: i64 = Math.floor(x);
  return n + 1;
}
```

```ts fix no-mixed-numbers
export function count(x: number): i64 {
  const n: i64 = toI64(Math.floor(x));
  return n + 1;
}
```

The other way needs nothing: a whole number becomes a `number` where it meets
one.

```ts example
type Line = { price: number; count: i64 };

function total(lines: Line[]): number {
  let sum = 0;
  for (const line of lines) {
    sum += line.price * line.count;
  }
  return sum;
}

export function bill(): string {
  const lines = [{ price: 2.5, count: 3 }, { price: 10, count: 1 }];
  const prices = [1, 2];
  prices.push(0.5);
  return `${total(lines)} ${prices.reduce((a, b) => a + b, 0)}`;
}
```

#### `integer-types-stay-apart`

Two integer types never mix by themselves, and neither does `f32` with another
type.

```ts reject integer-types-stay-apart
export function shift(n: i64, by: u8): i64 {
  return n + by;
}
```

```ts fix integer-types-stay-apart
export function shift(n: i64, by: u8): i64 {
  return n + toI64(by);
}
```

Each number type keeps its own range, and a conversion says where a value
changes type.

```ts example
export function bytes(n: i64): string {
  const xs: u8[] = [];
  for (let i = 0; i < n; i++) {
    xs.push(toU8(idiv(i * 255, n)));
  }
  let sum: u32 = 0;
  for (const x of xs) {
    sum += toU32(x);
  }
  const mean: f32 = toF32(sum) / toF32(n);
  const top: u8 = 255;
  return `${sum} ${mean} ${~top} ${toI8(-128.9)} ${toU64(sum) << 33}`;
}
```

### `bits-need-a-type`

`<<`, `>>`, `&`, `|`, `^` and `~` work on the bits of a number, so what they
give depends on how many bits it has. JavaScript cuts every number to 32 bits
first. tsw does not, so the type is written.

```ts reject bits-need-a-type
export function hash(xs: i64[]): i64 {
  let h = 0;
  for (const x of xs) {
    h = (h << 5) ^ x;
  }
  return h;
}
```

```ts fix bits-need-a-type
export function hash(xs: i64[]): i64 {
  let h: i64 = 0;
  for (const x of xs) {
    h = (h << 5) ^ x;
  }
  return h;
}
```

### `strict-parse`

JavaScript's `parseInt`, `parseFloat` and `Number` make a number out of text
that is not one: `parseInt("12abc")` is `12` and `Number("")` is `0`.
`parseI64` and `parseF64` read the whole text and give `null` when it is not a
number, and `parseI64(s, 16)` reads another base. `isNaN` and `isFinite` make a number of what they are given too:
`Number.isNaN` and `Number.isFinite` test a number.

```ts reject strict-parse
export function age(text: string): i64 {
  return parseInt(text, 10) ?? 0;
}
```

```ts fix strict-parse
export function age(text: string): i64 {
  return parseI64(text) ?? 0;
}
```

### `compare-with-nan`

`NaN` is not equal to anything, itself included, so `x === NaN` is always
false. `Number.isNaN` finds it.

```ts reject compare-with-nan
export function missing(x: number): boolean {
  return x === NaN;
}
```

```ts fix compare-with-nan
export function missing(x: number): boolean {
  return Number.isNaN(x);
}
```

### `parse-reads-text`

`parseI64` and `parseF64` read a number from a string. A number needs no
reading: convert it.

```ts reject parse-reads-text
export function whole(x: f64): i64 {
  return parseI64(x) ?? 0;
}
```

```ts fix parse-reads-text
export function whole(x: f64): i64 {
  return toI64(x);
}
```

### `to-fixed-f64`

`toFixed` is for `number`, `decimal` and whole numbers. Convert an `f32` with
`toF64` first.

```ts reject to-fixed-f64
export function label(x: f32): string {
  return x.toFixed(2);
}
```

```ts fix to-fixed-f64
export function label(x: f32): string {
  return toF64(x).toFixed(2);
}
```

### `to-fixed-digits`

`toFixed` takes one count of digits, from 0 to 28 on an `f64` and on a
`decimal`: as many as a decimal holds. One written in the code outside that
range is an error. One that the program works out, `x.toFixed(digits)`, stops
the program when it is outside. To go on instead, check it with `places(n)`,
which gives `Places | null`: `toFixed` with a `Places` never stops.

```ts reject to-fixed-digits
export function long(x: f64): string {
  return x.toFixed(30);
}
```

```ts fix to-fixed-digits
export function long(x: f64): string {
  return x.toFixed(28);
}
```

### `number-text-count`

`toString` takes a base from 2 to 36, `toPrecision` a count of digits from 1
to 100, `toExponential` a count of digits after the point from 0 to 100 and
`parseI64` a base from 2 to 36. One written in the code outside that range is
an error, and one that is only known while running stops the program.

```ts reject number-text-count
export function short(x: number): string {
  return x.toPrecision(0);
}
```

```ts fix number-text-count
export function short(x: number): string {
  return x.toPrecision(1);
}
```

### `number-text-without-locale`

`toLocaleString` follows the language settings of the machine it runs on:
the same number is `1,234.5` on one and `1.234,5` on another. Write the
digits with `toFixed`, and the separators in the program.

```ts reject number-text-without-locale
export function price(x: number): string {
  return x.toLocaleString();
}
```

```ts fix number-text-without-locale
export function price(x: number): string {
  return x.toFixed(2);
}
```

## The form of a program

A program declares its names and types, and the compiler refuses a form it does
not know where it stands.

### `known-name`

A name in the code is declared in the program, in the world or in this library.

```ts reject known-name
export function twice(n: i64): i64 {
  return double(n);
}
```

```ts fix known-name
function double(n: i64): i64 {
  return n * 2;
}

export function twice(n: i64): i64 {
  return double(n);
}
```

### `program-size`

A program has a limit where compiling would take too long or run out of stack:
10,000 operators, brackets and nested statements open at once, and 16 `<(`
open at once where a value starts. Its text and tables fit in the 4 GiB that a
wasm memory holds. Split a longer value into parts with `const` or a function.

### `library-names`

A part of tsw's library is written in tsw, and its own functions have names
that start with `tsw$`. A program does not use or declare such a name.

```ts reject library-names
export function tsw$twice(n: i64): i64 {
  return n * 2;
}
```

```ts fix library-names
export function twice(n: i64): i64 {
  return n * 2;
}
```

### `one-definition`

A name is declared once: one function, type, class or parameter of a name.

```ts reject one-definition
function step(n: i64): i64 {
  return n + 1;
}

export function first(n: i64): i64 {
  return step(n);
}

type Row = { n: i64 };
type Row = { m: i64 };
```

```ts fix one-definition
function step(n: i64): i64 {
  return n + 1;
}

type Row = { n: i64 };
type Other = { m: i64 };

export function first(n: i64): i64 {
  const a: Row = { n: step(n) };
  const b: Other = { m: a.n };
  return b.m;
}
```

### `type-mismatch`

A value has the type its place wants. A list goes where a list that is only
read is asked when its elements are kept the same way: an `i64[]` is copied,
`[...xs]`, to go where a `readonly number[]` is asked.

```ts reject type-mismatch
export function label(n: i64): string {
  const text: string = n;
  return text;
}
```

```ts fix type-mismatch
export function label(n: i64): string {
  const text: string = `${n}`;
  return text;
}
```

### `argument-count`

A call passes as many arguments as the function takes.

```ts reject argument-count
function add(a: i64, b: i64): i64 {
  return a + b;
}

export function next(n: i64): i64 {
  return add(n);
}
```

```ts fix argument-count
function add(a: i64, b: i64): i64 {
  return a + b;
}

export function next(n: i64): i64 {
  return add(n, 1);
}
```

### `every-path-returns`

A function with a result returns a value on every path, or throws. One whose
result is `never` throws on every path.

```ts reject every-path-returns
export function sign(n: i64): i64 {
  if (n < 0) {
    return -1;
  }
}
```

```ts fix every-path-returns
export function sign(n: i64): i64 {
  if (n < 0) {
    return -1;
  }
  return 1;
}
```

### `write-types`

A parameter has its type written down. A parameter with a literal default takes
the default's type, and a function passed where a function type is known takes
its types from there. A result's type may be left out: the compiler reads it
from what the function returns, as `tsc` does. A function that calls itself,
directly or through others, writes it.

A field takes its type from the value it starts with, `count = 0`, and becomes a
`number` when one is put into it, as a `let` does. A `readonly` field that starts
with a literal is known to hold that one. A field writes its type when its value
is `null` or `[]`, when the constructor sets it, and when its value needs the
type of the field itself.

A field may hold an arrow function that uses `this`, `add = (n: i64) => {
this.count += n; };`. Unlike a method it is a value, `items.forEach(till.add)`,
and `this` in it is always the object it was made for. Such a function stays in
the program, and so does an object that holds one: a function for the host copies
what it needs first, see [`no-capture-this`](#no-capture-this).

```ts example
class Till {
  readonly kind = "till";
  count = 0;
  total = 0;
  open = false;
  notes: string[] = [];

  add(price: number): void {
    this.count += 1;
    this.total += price;
  }
}

export function run(n: i64): string {
  const till = new Till();
  till.add(n + 0.5);
  const kind: "till" = till.kind;
  return `${kind} ${till.count} ${till.total}`;
}
```

```ts reject write-types
export function twice(n) {
  return n * 2;
}
```

```ts fix write-types
export function twice(n: i64): i64 {
  return n * 2;
}
```

### `valid-syntax`

A program is written in the syntax of TypeScript; a name that is a keyword and
a `break` outside a loop are refused too.

```ts reject valid-syntax
export function run(n: i64): i64 {
  if (n > 3 {
    return 1;
  }
  return 0;
}
```

```ts fix valid-syntax
export function run(n: i64): i64 {
  if (n > 3) {
    return 1;
  }
  return 0;
}
```

### `no-any`

`any` switches the checks off, so a value has a type of its own: a union for
one of several kinds, or a type parameter for any type. `unknown` is a value
that the program has yet to look at, see [Unknown values](#unknown-values).

```ts reject no-any
export function show(x: any): string {
  return `${x}`;
}
```

```ts fix no-any
export function show(x: i64): string {
  return `${x}`;
}
```

### `top-level-declarations`

The top level of a file holds imports, types, constants, functions and
classes, and runs nothing.

```ts reject top-level-declarations
export function one(): i64 {
  return 1;
}

one();
```

```ts fix top-level-declarations
function one(): i64 {
  return 1;
}

export function start(): i64 {
  return one();
}
```

### `known-type-form`

A type is a name, an array, a tuple, a function type, a union with `null`, a
union of strings, of numbers, of object types with a `kind` or of kinds,
`string | number`, a [text type](#text-types) or one
[made from other types](#types-made-from-other-types). A tuple type names a
fixed number of values. In the methods of a class `this` is a type too, the
class itself, for a method that gives `this` back: `where(p: string): this`.

```ts reject known-type-form
type Line = [string, ...i64[]];

export function count(n: i64): i64 {
  const line: Line = ["a", n, 2];
  return line.length;
}
```

```ts fix known-type-form
type Line = [string, i64[]];

export function count(n: i64): i64 {
  const line: Line = ["a", [n, 2]];
  return line[1].length;
}
```

### `type-argument-count`

A generic type or function takes as many type arguments as it declares.

```ts reject type-argument-count
type Box<T> = { value: T };

export function open(n: i64): i64 {
  const b: Box<i64, i64> = { value: n };
  return b.value;
}
```

```ts fix type-argument-count
type Box<T> = { value: T };

export function open(n: i64): i64 {
  const b: Box<i64> = { value: n };
  return b.value;
}
```

### `null-with-a-type`

`null` alone does not say what else the value may be, so its place has a type.

```ts reject null-with-a-type
export function none(): i64 {
  const x = null;
  return x ?? 0;
}
```

```ts fix null-with-a-type
export function none(): i64 {
  const x: i64 | null = null;
  return x ?? 0;
}
```

### `type-depth`

A type alias does not stand for itself. A type that holds itself is an object
type with a name.

```ts reject type-depth
type Tree = Tree[];

export function count(): i64 {
  const t: Tree = [];
  return t.length;
}
```

```ts fix type-depth
type Tree = { below: Tree[] };

export function count(): i64 {
  const t: Tree = { below: [] };
  return t.below.length;
}
```

### `void-is-not-a-value`

A function that returns nothing gives no value to keep or to pass. A generic
function that calls one it was given, `retry(() => save())`, may have `void`
as its type argument, and passes on that there is nothing.

```ts reject void-is-not-a-value
type Done = { result: void };

export function run(n: i64): i64 {
  return n;
}
```

```ts fix void-is-not-a-value
type Done = { result: i64 };

export function run(n: i64): i64 {
  const d: Done = { result: n };
  return d.result;
}
```

### `plain-fields`

An object type lists fields, each `name: Type`, and methods, each
`name(a: T): Type`. A method is always there, has one signature and says its
result: a function that may be left out is a field, `merge?: (a: T) => Type`,
and the fix writes `merge?(a: T): Type` so. Keys that come while the program runs are a [record](#records), which
has no other fields.

```ts reject plain-fields
type Scores = { [name: string]: i64; best: i64 };

export function run(n: i64): i64 {
  return n;
}
```

```ts fix plain-fields
type Scores = { points: Record<string, i64>; best: i64 };

export function run(n: i64): i64 {
  const all: Scores = { points: { a: n, b: 2 }, best: 0 };
  for (const p of Object.values(all.points)) {
    all.best = Math.max(all.best, p);
  }
  return all.best;
}
```

### `tag-in-unions`

The members of a union of object types share one field that tells them apart,
and a literal of the union says which one it is, or each member has a field that
the others lack, `{ and: Rule[] } | { or: Rule[] }`, and `"and" in rule` says
which one it is. No member may leave such a field out, `and?: Rule[]`, since an
object without it would be none of them. The shared field has any name, and
in each member a string literal, `true` or `false` of its own. A member may
have several strings, `{ kind: "add" | "sub"; left: Node; right: Node }`, that
no other member has; it stays one member, so `=== "add"` tells which kind it is
and leaves its type as it was, and the host sees a case for each kind. Classes
need no such field, since `x instanceof Box` tells them apart, and one object
type may stand beside them.

```ts reject tag-in-unions
type Shape = { side: i64 } | { side: i64; height?: i64 };

export function run(n: i64): i64 {
  return n;
}
```

```ts fix tag-in-unions
type Shape = { kind: "square"; side: i64 } | { kind: "box"; side: i64; height: i64 };

export function run(n: i64): i64 {
  const s: Shape = { kind: "square", side: n };
  return s.side;
}
```

### `whole-characters`

A string holds whole characters, so an escape does not write half of one.

```ts reject whole-characters
export function half(): string {
  return "\uD83D";
}
```

```ts fix whole-characters
export function whole(): string {
  return "\u{1F600}";
}
```

### `readonly-types`

`readonly` stands before an array type, and `Readonly<T>` around an object
type or an array type.

```ts reject readonly-types
export function same(n: Readonly<i64>): i64 {
  return n;
}
```

```ts fix readonly-types
type Row = { n: i64 };

export function same(n: i64): i64 {
  const r: Readonly<Row> = { n: n };
  return r.n;
}
```

### `plain-parameters`

A parameter is a name or a pattern, with a type. In a constructor, `private`,
`public` or `readonly` before a name makes it a field too, which is set before
the rest of the constructor runs, or right after `super(...)`:

```ts example
class Seat {
  constructor(
    readonly row: i64,
    private taken = false,
  ) {}

  take(): boolean {
    const free = !this.taken;
    this.taken = true;
    return free;
  }
}

export function run(n: i64): string {
  const seat = new Seat(n);
  return `${seat.row} ${seat.take()} ${seat.take()}`;
}
```

`protected` is not one of them, since only errors have classes made from them.

```ts reject plain-parameters
class Seat {
  constructor(protected row: i64) {}

  at(): i64 {
    return this.row;
  }
}

export function run(n: i64): i64 {
  return new Seat(n).at();
}
```

```ts fix plain-parameters
class Seat {
  constructor(private row: i64) {}

  at(): i64 {
    return this.row;
  }
}

export function run(n: i64): i64 {
  return new Seat(n).at();
}
```

### `rest-parameters`

The last parameter of a function, a method or a constructor can take any
number of values, `...xs: i64[]`. The function gets them as a new list. A call
passes values one by one, spreads a list, or mixes both, `sum(1, ...xs, 2)`.
Only a rest parameter takes a spread list, since how many values a list holds
is known only when the program runs. The host passes and takes a fixed number
of values.

A function type may end the same way, `(...xs: number[]) => number`, and
`Math.max`, a function with a `...rest` and one with a fixed number of
parameters all go there. Such a place may call its function with no value at
all, so a parameter that needs one is refused there, where TypeScript takes it
and JavaScript gives `undefined`: write a default for it, `(x = 0) =>
Math.sqrt(x)`.

```ts reject rest-parameters
function area(w: i64, h: i64): i64 {
  return w * h;
}

export function run(n: i64): i64 {
  const size = [n, 2];
  return area(...size);
}
```

```ts fix rest-parameters
function sum(...xs: i64[]): i64 {
  return xs.reduce((s, x) => s + x, 0);
}

export function run(n: i64): i64 {
  const size = [n, 2];
  return sum(...size) + sum(1, ...size, 3);
}
```

```ts example
const FORMULAS: Record<string, (...xs: number[]) => number> = {
  max: Math.max,
  round: (x = 0, digits = 0) => Math.round(x * 10 ** digits) / 10 ** digits,
  count: (...xs) => xs.length,
};

export function formula(name: string, a: number, b: number): number {
  const f = FORMULAS[name];
  return f ? f(a, b) : 0;
}
```

### `plain-members`

A class member has a plain name and is public, `private` or named with `#`.
The one other name is `*[Symbol.iterator]()`, a public generator without
parameters that a loop over the object goes through, see
[`for-of-arrays`](#for-of-arrays).

```ts reject plain-members
class Counter {
  protected n: i64 = 0;
  bump(): i64 {
    this.n += 1;
    return this.n;
  }
}

export function run(): i64 {
  return new Counter().bump();
}
```

```ts fix plain-members
class Counter {
  private n: i64 = 0;
  bump(): i64 {
    this.n += 1;
    return this.n;
  }
}

export function run(): i64 {
  const c = new Counter();
  return c.bump();
}
```

### `one-constructor`

A class has one constructor, with a body, and it does not wait.

```ts reject one-constructor
class Box {
  n: i64;
  constructor(n: i64);
  constructor(n: i64) {
    this.n = n;
  }
}

export function run(n: i64): i64 {
  const b = new Box(n);
  return b.n;
}
```

```ts fix one-constructor
class Box {
  n: i64;
  constructor(n: i64) {
    this.n = n;
  }
}

export function run(n: i64): i64 {
  const b = new Box(n);
  return b.n;
}
```

### `no-constructor-return`

A constructor makes `this` and returns nothing.

```ts reject no-constructor-return
class Box {
  n: i64;
  constructor(n: i64) {
    this.n = n;
    return;
  }
}

export function run(n: i64): i64 {
  const b = new Box(n);
  return b.n;
}
```

```ts fix no-constructor-return
class Box {
  n: i64;
  constructor(n: i64) {
    this.n = n;
  }
}

export function run(n: i64): i64 {
  const b = new Box(n);
  return b.n;
}
```

### `resource-methods-only`

A host resource is a handle, so its class declares methods and no fields.

```ts reject resource-methods-only
declare class Item {
  price: i64;
}

declare function getItem(id: i64): Item;

export function price(id: i64): i64 {
  return getItem(id).price;
}
```

```ts fix resource-methods-only
declare class Item {
  price(): i64;
}

declare function getItem(id: i64): Item;

export function price(id: i64): i64 {
  const item = getItem(id);
  return item.price();
}
```

### `no-host-defaults`

A `declare function` has no body and no default values. A parameter the
program may leave out is written with `?`, `declare function find(text:
string, limit?: i64): Item[];`, and the host gets nothing there and gives it a
meaning.

```ts reject no-host-defaults
declare function getNum(id: i64, extra: i64 = 1): i64;

export function run(n: i64): i64 {
  return getNum(n);
}
```

```ts fix no-host-defaults
declare function getNum(id: i64): i64;

export function run(n: i64): i64 {
  return getNum(n);
}
```

### `number-in-range`

A number fits the type of its place.

```ts reject number-in-range
export function top(): u8 {
  const x: u8 = 256;
  return x;
}
```

```ts fix number-in-range
export function top(): u8 {
  const x: u8 = 255;
  return x;
}
```

### `known-operator`

An operator works on the types it is for, and `>>>` is not part of the
language. `"name" in x` asks which member of a union `x` is, see
[`in-asks-a-member`](#in-asks-a-member), and `Object.hasOwn(record, key)` asks a
`Record`.

```ts reject known-operator
export function both(a: boolean, b: boolean): boolean {
  return a & b;
}
```

```ts fix known-operator
export function both(a: boolean, b: boolean): boolean {
  return a && b;
}
```

### `strict-equality`

`==` converts its sides before it compares them. `===` does not. `== null`
and `!= null` compare with `null` alone, so they are allowed.

```ts reject strict-equality
export function same(a: i64, b: i64): boolean {
  return a == b;
}
```

```ts fix strict-equality
export function same(a: i64, b: i64): boolean {
  return a === b;
}
```

### `comparable-values`

`===` compares two values of one type, and `<` orders numbers and strings.
Numbers, strings, booleans and decimals are the same when their values are.
Objects, lists and functions are the same when they are the very same one, as
in JavaScript: a change made through one name is seen through the other. Two
objects with equal fields are not the same, so compare the fields for that.

- `Set`, the keys of a `Map`, `includes` and `indexOf` find objects, lists and
  functions the same way.
- A top-level function is one value wherever its name stands. A function made
  inside another one is a new value each time its line runs, and each use of
  its name gives that same value.
- An object or a list that comes from the host is a new one each time, also
  one that the program gave it before.
- Two dates are compared with `equals` or `Temporal.PlainDate.compare`, and two
  patterns by their text.

```ts example
type Row = { id: i64; done: boolean };
type Listener = (row: Row) => void;

class Rows {
  #heard = new Set<Listener>();
  #rows: Row[] = [];

  onChange(f: Listener): () => boolean {
    this.#heard.add(f);
    return () => this.#heard.delete(f);
  }

  put(row: Row): void {
    if (this.#rows.includes(row)) return;
    this.#rows.push(row);
    for (const f of this.#heard) f(row);
  }
}

export function run(n: i64): string {
  const rows = new Rows();
  let sum = 0;
  const add = (row: Row): void => {
    sum += row.id;
  };
  const stop = rows.onChange(add);
  rows.onChange(add);
  const first: Row = { id: n, done: false };
  rows.put(first);
  rows.put(first);
  rows.put({ ...first });
  return `${sum} ${stop()} ${stop()}`;
}
```

```ts reject comparable-values
export function sameDay(a: string, b: string): boolean {
  const from = Temporal.PlainDate.from(a);
  const to = Temporal.PlainDate.from(b);
  return from === to;
}
```

```ts fix comparable-values
export function sameDay(a: string, b: string): boolean {
  const from = Temporal.PlainDate.from(a);
  const to = Temporal.PlainDate.from(b);
  return from.equals(to);
}
```

### `new-is-never-the-same`

An object, a list or a function written on the spot is a new one, so nothing is
the same as it: `a === { x: 1 }` and `xs === []` would always be false, and a
`Set` would never have it. Compare the fields, or ask for the length. A list
that an `unknown` holds is new as well once it is read as a `readonly string[]`:
compare what is in it.

```ts reject new-is-never-the-same
type Point = { x: i64; y: i64 };

export function atStart(x: i64, y: i64): boolean {
  const p: Point = { x, y };
  return p === { x: 0, y: 0 };
}
```

```ts fix new-is-never-the-same
type Point = { x: i64; y: i64 };

export function atStart(x: i64, y: i64): boolean {
  const p: Point = { x, y };
  return p.x === 0 && p.y === 0;
}
```

### `boolean-conditions`

A condition tests something that can change. A literal is always the same, and
is most often a comparison that lost its left side.

```ts reject boolean-conditions
export function small(n: i64): i64 {
  if (n === 1 || 2) {
    return 1;
  }
  return 0;
}
```

```ts fix boolean-conditions
export function small(n: i64): i64 {
  if (n === 1 || n === 2) {
    return 1;
  }
  return 0;
}
```

```ts example
type Item = { name: string; count: i64; note: string | null };

export function label(name: string, count: i64): string {
  const it: Item = { name, count, note: count > 2 ? name : null };
  if (!it.name) {
    return "none";
  }
  const note = it.note ?? "no note";
  return it.count && it.note !== null ? `${it.name}: ${it.note}` : note;
}
```

### `zero-is-not-missing`

A condition takes `0` and empty text as false, and `null` too. So a number or
text that may be missing is compared with `null`, or given a value with `??`,
and a `0` that is there counts as there. The fix does this. To take `0` or
empty text as missing as well, write it: `(n ?? 0) !== 0`. A condition on
`name?.trim()` asks for text that is not empty, and the fix writes that:
`(name != null && name.trim() !== "")`.

```ts reject zero-is-not-missing
type Item = { stock: i64 | null; note?: string };

export function label(n: i64): string {
  const it: Item = { stock: n > 5 ? null : n };
  if (!it.stock) {
    return "not counted yet";
  }
  return `${it.stock} left, ${it.note ?? "no note"}`;
}
```

```ts fix zero-is-not-missing
type Item = { stock: i64 | null; note?: string };

export function label(n: i64): string {
  const it: Item = { stock: n > 5 ? null : n };
  if (it.stock === null) {
    return "not counted yet";
  }
  return `${it.stock} left, ${it.note ?? "no note"}`;
}
```

### `one-type-both-sides`

`a || b` and `a && b` give one of their sides, so both have one type. `n && ok`
gives the number `0` when `n` is `0`.

```ts reject one-type-both-sides
export function open(n: i64, ok: boolean): boolean {
  const both = n && ok;
  return both ? true : false;
}
```

```ts fix one-type-both-sides
export function open(n: i64, ok: boolean): boolean {
  const both = n !== 0 && ok;
  return both ? true : false;
}
```

### `never-null`

A test for `null` stands only where the value may be `null`, and so do `??`,
`??=` and `?.`.

```ts reject never-null
export function get(n: i64): i64 {
  return n ?? 0;
}
```

```ts fix never-null
export function get(n: i64 | null): i64 {
  return n ?? 0;
}
```

A change that reads the old value may say with `!` that it is there, as any other
use does: `row.count! += 1` and `counts[name]!++` stop the program at a `null`. A
place that is only set needs no `!`, and `row.count! = 1` is an error.

### `object-spread`

A spread copies the fields of an object. Fields written after it take the
place of the ones it gives, so a field written before a spread that has the
same one would never be used. A spread that gives none of the fields of the
type it fills is refused too, since it would do nothing. A spread may give its
fields only sometimes: `...(note && { note })`, `...(n > 2 ? { size: 2 } : {})`
and `...found`, where `found` may be `null`, leave them as they were.

```ts reject object-spread
type Row = { a: i64; b: i64 };

export function run(n: i64): i64 {
  const r: Row = { a: n, b: 1 };
  const s: Row = { b: 2, ...r };
  return s.b;
}
```

```ts fix object-spread
type Row = { a: i64; b: i64 };

export function run(n: i64): i64 {
  const r: Row = { a: n, b: 1 };
  const s: Row = { ...r, b: 2 };
  return s.b;
}
```

### `known-field`

A field in the code is a field of the type.

```ts reject known-field
type Row = { count: i64 };

export function run(n: i64): i64 {
  const r: Row = { count: n };
  return r.total;
}
```

```ts fix known-field
type Row = { count: i64 };

export function run(n: i64): i64 {
  const r: Row = { count: n };
  return r.count;
}
```

### `every-field`

An object literal gives every field of its type but those written with `?`.
A spread that may leave a field out, or that is there only sometimes, does not
give it: write the field before the spread.

```ts reject every-field
type Row = { count: i64; name: string };

export function run(n: i64): i64 {
  const r: Row = { count: n };
  return r.count;
}
```

```ts fix every-field
type Row = { count: i64; name: string };

export function run(n: i64): i64 {
  const r: Row = { count: n, name: "" };
  return r.count;
}
```

### `typed-empty-array`

An empty array has no element to give its type, so its place says it.

```ts reject typed-empty-array
export function run(n: i64): i64 {
  const xs = [];
  return xs.length + n;
}
```

```ts fix typed-empty-array
export function run(n: i64): i64 {
  const xs: i64[] = [];
  return xs.length + n;
}
```

### `as-const-literals`

`as const` goes on a literal: a string, a number, a boolean, or a list or an
object written in place. It keeps every part readonly and gives it the type of
its own value, so `["red", "green"] as const` is `readonly ["red", "green"]`,
its `xs[0]` is `"red"` and never `null`, and its length is known. A list whose
elements do not share one type is a [tuple](#tuples), `["ok", 200] as const`.
A part that is a value made elsewhere keeps its own type: in
`[row.id, row] as const` the pair does not change, and the row still may.
A list spread into it is one made with `as const` too.

```ts reject as-const-literals
export function run(n: i64): i64 {
  const twice = n as const;
  return twice * 2;
}
```

```ts fix as-const-literals
const STEPS = [1, 2, 5] as const;
const PLAN = { name: "basic", seats: 3 } as const;

export function run(n: i64): i64 {
  return n * STEPS[1] + PLAN.seats;
}
```

### `as-const-length`

A list made with `as const` has as many elements as it is written with, so
asking for one past its end is a mistake.

```ts reject as-const-length
const NAMES = ["sun", "mon"] as const;

export function third(): string {
  return NAMES[2];
}
```

```ts fix as-const-length
const NAMES = ["sun", "mon", "tue"] as const;

export function third(): string {
  return NAMES[2];
}
```

### `arrow-functions`

A function inside a function is an arrow function.

```ts reject arrow-functions
export function run(n: i64): i64 {
  const xs: i64[] = [1, 2];
  const ys = xs.map(function (x: i64): i64 {
    return x * n;
  });
  return ys.length;
}
```

```ts fix arrow-functions
export function run(n: i64): i64 {
  const xs: i64[] = [1, 2];
  const ys = xs.map((x) => x * n);
  return ys.length;
}
```

### `callable-values`

Only a function is called.

```ts reject callable-values
export function run(n: i64): i64 {
  const twice = n * 2;
  return twice();
}
```

```ts fix callable-values
export function run(n: i64): i64 {
  const twice = (): i64 => n * 2;
  return twice();
}
```

### `index-arrays`

`a[i]` reads an array or a string, and `a[i] = x` changes an array. A string
does not change: make a new one. An object's field is read by its name or by a
[key](#object-types).

```ts reject index-arrays
export function starred(s: string): string {
  s[0] = "*";
  return s;
}
```

```ts fix index-arrays
export function starred(s: string): string {
  return "*" + s.slice(1);
}
```

### `known-syntax`

The parts of JavaScript that are not in the language are refused where they
stand.

```ts reject known-syntax
type Row = { a: i64 };

export function run(n: i64): i64 {
  const r: Row = { ["a"]: n };
  return r.a;
}
```

```ts fix known-syntax
type Row = { a: i64 };

export function run(n: i64): i64 {
  const r: Row = { a: n };
  return r.a;
}
```

### `known-statement`

`for ... in` and `with` are not statements of the language. `for ... of` goes
through the values of a list, and `for (const k of Object.keys(r))` through the
keys of a `Record`.

```ts reject known-statement
export function total(n: i64): i64 {
  const xs: i64[] = [n, 2];
  let sum = 0;
  for (const i in xs) {
    sum += 1;
  }
  return sum;
}
```

```ts fix known-statement
export function total(n: i64): i64 {
  const xs: i64[] = [n, 2];
  let sum = 0;
  for (const x of xs) {
    sum += x;
  }
  return sum;
}
```

### `let-or-const`

`var` belongs to the whole function. `let` and `const` belong to their block.

```ts reject let-or-const
export function run(n: i64): i64 {
  var x = n;
  return x;
}
```

```ts fix let-or-const
export function run(n: i64): i64 {
  const x = n;
  return x;
}
```

### `set-before-read`

A `let` with a type may get its value later. It is read only where every way
that leads there has set it, so nothing ever reads a value that is not there.

```ts reject set-before-read
export function run(n: i64): string {
  let size: string;
  if (n > 10) {
    size = "large";
  }
  return size;
}
```

```ts fix set-before-read
export function run(n: i64): string {
  let size: string;
  if (n > 10) {
    size = "large";
  } else {
    size = "small";
  }
  return size;
}
```

A function that uses such a variable is made after it is set, or sets it itself. A
`function` declaration may stand anywhere: it counts as made where it is first
used.

### `only-let-changes`

A `const` keeps its value, and so does the error that a `catch` names. A value
that changes is a `let` or a parameter. A parameter is the function's own: a
change to it is not seen by the call that gave it.

```ts reject only-let-changes
export function run(n: i64): i64 {
  const left = n;
  left -= 1;
  return left;
}
```

```ts fix only-let-changes
export function run(n: i64): i64 {
  let left = n;
  left -= 1;
  return left;
}
```

### `assignment-in-parentheses`

An assignment inside a larger expression stands in parentheses of its own and
gives the value that it set: `(x = value)`, `(total += n)`, `(row.name ??= "none")`.
The parentheses show that the change is meant, so `if (x = 5)`, where `x === 5`
was meant, is an error. In a loop it reads one value after another:
`while ((row = next()) !== null)`. Right after another assignment it needs none:
`a = b = 1` sets both.

```ts reject assignment-in-parentheses
export function run(n: i64): i64 {
  let x = 0;
  const y = x = n;
  return x + y;
}
```

```ts fix assignment-in-parentheses
export function run(n: i64): i64 {
  let x = 0;
  const y = (x = n);
  return x + y;
}
```

`++` and `--` need none: `i++` gives the number before the change and `++i` the
one after it. Everything runs from left to right, so `xs[i++] = i` puts the new
`i` where the old one says, and in `a + (a = 2)` the first `a` is the old one.

A pattern, `[a, b] = [b, a]`, sets its parts and gives no value, so it stays a
statement.

### `statement-does-something`

A value that nothing uses is a mistake. `ready && save();` and
`ready ? save() : wait();` are written as an `if`, which `tsw fix` does. An
object of the program's own class can be made and left, since its constructor may
do something.

```ts reject statement-does-something
export function run(n: i64): i64 {
  n + 1;
  return n;
}
```

```ts fix statement-does-something
export function run(n: i64): i64 {
  const m = n + 1;
  return m;
}
```

### `for-of-declares`

`for ... of` declares its variable.

```ts reject for-of-declares
export function run(n: i64): i64 {
  const xs: i64[] = [1, n];
  let x = 0;
  for (x of xs) {
  }
  return x;
}
```

```ts fix for-of-declares
export function run(n: i64): i64 {
  const xs: i64[] = [1, n];
  let last = 0;
  for (const x of xs) {
    last = x;
  }
  return last;
}
```

### `switch-on-kinds`

`switch` works on the field that tells the members of a union apart, on a
union of strings, on numbers, on a `string`, on a `boolean`, and on any of
these that may be `null`. Objects, arrays and decimals are not compared by it:
test them with `if`.

```ts reject switch-on-kinds
export function run(n: i64): i64 {
  const price = toDecimal(n);
  switch (price) {
    default:
      return 0;
  }
}
```

```ts fix switch-on-kinds
export function run(n: i64): i64 {
  const price = toDecimal(n);
  if (price.gt(decimal("10"))) {
    return 10;
  }
  return 0;
}
```

A `switch` on numbers, text or booleans tests its cases from the top, as
JavaScript does, so a case may be any value of the type, and `switch (true)`
takes the first case that is true. It needs no `default`: when no case fits,
the program goes on after the `switch`.

```ts example
export function name(n: i64): string {
  switch (n) {
    case 0:
      return "none";
    case 1:
    case 2:
      return "a few";
  }
  return "many";
}

export function grade(score: f64): string {
  switch (true) {
    case score >= 90:
      return "A";
    case score >= 70:
      return "B";
    default:
      return "C";
  }
}
```

### `case-forms`

On a union, a `case` is a string of the union, each once. Each body but the
last ends with `break`, `return` or `continue`. `default` has a body of its
own.

```ts reject case-forms
type Size = "s" | "l";

export function run(n: i64): i64 {
  const size: Size = n > 3 ? "l" : "s";
  switch (size) {
    case "s":
    default:
      return 3;
  }
}
```

```ts fix case-forms
type Size = "s" | "l";

export function run(n: i64): i64 {
  const size: Size = n > 3 ? "l" : "s";
  switch (size) {
    case "s":
      return 1;
    default:
      return 3;
  }
}
```

## Decimals

`decimal` is an exact decimal number for money and other amounts that must
not round on their own: a whole number below 2^96 with 0 to 28 digits after
the point. It gives the same results as Rust's `rust_decimal`, except that
`add`, `sub` and `mul` stop the program where `rust_decimal` would round.

- Make one with `decimal("12.50")` from a string literal, which the compiler
  checks; `parseDecimal(s)` from any string, which gives `decimal | null`;
  or `toDecimal(n)` from an `i64`. A decimal string is an optional `-`,
  digits, and optionally `.` and more digits: no `+`, no exponent, no
  spaces.
- Methods: `a.add(b)`, `a.sub(b)`, `a.mul(b)`, `a.div(b)`, `a.round(n)`,
  `a.neg()`, `a.abs()`, `a.cmp(b)` (`-1`, `0` or `1` as `i64`), `a.eq(b)`,
  `a.lt(b)`, `a.le(b)`, `a.gt(b)`, `a.ge(b)`, `a.toString()` and
  `a.toFixed(n)`. A template prints a decimal as `toString` does: `${a}`.
- `add`, `sub` and `mul` are exact. The result keeps the larger number of
  digits after the point for `add` and `sub`, and the sum of both for `mul`:
  `decimal("1.50").mul(decimal("2"))` is `3.00`. When one side of `add` or
  `sub` is zero, the result is the other side as it is, with its own digits:
  `decimal("2").add(decimal("0.00"))` is `2`, not `2.00`, and
  `decimal("0").sub(a)` is `a.neg()`. A zero result of `mul` is `0`. When the
  exact result does not fit, trailing zeros after the point are dropped until
  it does, and if it still does not fit, the program stops.
- `div` is exact when it can be, and otherwise rounds half to even at the
  28th digit, or earlier when the number is too large to keep 28:
  `decimal("10").div(decimal("4"))` is `2.50` and
  `decimal("1").div(decimal("3"))` is `0.3333333333333333333333333333`.
  Division by zero, and a result too large to hold, stop the program.
- `a.round(n)` rounds half to even to `n` digits after the point, so
  `decimal("2.345").round(2)` is `2.34`. A negative `n` stops the program;
  an `n` at or past the number's digits leaves it as it is, so
  `decimal("2").round(2)` is `2`. `round` never adds digits.
- `a.toFixed(n)` writes the decimal as a string with exactly `n` digits after
  the point: it rounds half to even as `round(n)` does, then adds zeros.
  `decimal("2").toFixed(2)` is `"2.00"`, `decimal("2.345").toFixed(2)` is
  `"2.34"` and `decimal("-0.001").toFixed(2)` is `"0.00"`. `n` is
  from 0 to 28, as for an `f64`.
  Show money with `toFixed(2)`; `toString` shows the digits the number has.
  In `rust_decimal` the same text is `round_dp(n)` followed by `rescale(n)`;
  `format!("{:.2}", d)` cuts digits instead of rounding them.
- `toFixed` takes the same counts on a decimal and on an `f64`, but each
  rounds its own value. A decimal holds `0.125` and `1.015` exactly and
  rounds a half to even; an `f64` holds the nearest binary value and rounds
  that value half up, as JavaScript does:

  | | `f64` | `decimal` |
  |---|---|---|
  | `0.125`, `toFixed(2)` | `"0.13"` | `"0.12"` |
  | `1.015`, `toFixed(2)` | `"1.01"` (stored as `1.01499...`) | `"1.02"` |
  | `-0.001`, `toFixed(2)` | `"-0.00"` | `"0.00"` |

- `places(n)` checks a count of digits once: it gives a `Places` when the
  `i64` `n` is from 0 to 28, and `null` otherwise, so `toFixed` with a
  `Places` never stops the program. A `Places` does nothing else: no
  operators, no comparison, and a template prints it as its number. It
  crosses to the host as its count (see
  [Values that cross to the host](#values-that-cross-to-the-host)).
- A decimal never mixes with `i64` or `f64`: operators do not work on it,
  numbers are not decimals, and only `toDecimal` converts, from `i64`. It
  crosses to the host as its exact number (see
  [Values that cross to the host](#values-that-cross-to-the-host)).

### `decimal-methods`

Operators do not work on a decimal, so that every step that can stop the
program or round is a visible method call.

```ts reject decimal-methods
export function total(price: string, qty: i64): string {
  const p = parseDecimal(price) ?? decimal("0");
  const t = p * toDecimal(qty);
  return t.toString();
}
```

```ts fix decimal-methods
export function total(price: string, qty: i64): string {
  const p = parseDecimal(price) ?? decimal("0");
  const t = p.mul(toDecimal(qty));
  return t.toString();
}
```

### `decimal-literal`

A decimal is written as a string, `decimal("0.1")`, so that it is exact. A
number in a decimal's place is an error, and `decimal` takes only a string
literal it can check.

```ts reject decimal-literal
export function tax(amount: string): string {
  const a = parseDecimal(amount) ?? decimal("0");
  return a.mul(0.1).round(2).toString();
}
```

```ts fix decimal-literal
export function tax(amount: string): string {
  const a = parseDecimal(amount) ?? decimal("0");
  return a.mul(decimal("0.1")).round(2).toString();
}
```

### `show-digits-with-to-fixed`

Adding or subtracting a zero gives back the other decimal as it is, so
`.add(decimal("0.00"))` does not give `2` two digits after the point. A zero
literal with digits after the point in `add` or `sub` is an error; write the
digits with `toFixed`.

```ts reject show-digits-with-to-fixed
export function price(amount: string): string {
  const a = parseDecimal(amount) ?? decimal("0");
  return a.round(2).add(decimal("0.00")).toString();
}
```

```ts fix show-digits-with-to-fixed
export function price(amount: string): string {
  const a = parseDecimal(amount) ?? decimal("0");
  return a.toFixed(2);
}
```

## Strings

- A `string` is text that does not change. Build one with a template,
  `` `Count: ${n}` ``, or join two strings with `+`; `s += t` adds to a
  string variable or field. A `let` that a loop adds to grows in place, so a
  text built from many parts takes time and memory in step with its length; one
  in a field or in a variable that an inner function shares is copied each time.
- A template takes a string, a number, a `decimal`, a boolean or an error. An
  `f64` prints as JavaScript prints it: `0.1`, `1e+21`, `NaN`, `-Infinity`.
  `String(x)` gives the same text as `` `${x}` ``.
- `a === b` and `a !== b` compare the text. `s.length` counts UTF-16 units,
  as JavaScript does, so `"😀".length` is 2. Each string keeps that count,
  so `s.length` takes the same time however long `s` is.
- `<`, `<=`, `>` and `>=` order strings by their UTF-16 units, as
  JavaScript does: `"B" < "a"`, `"가" < "나"`, and `"\uFFFF"` comes after
  `"😀"`, whose first unit is a surrogate.
- `s[i]` and `s.at(i)` give the character at a position, `null` where there is
  none; `at` counts a negative position from the end. `s.charAt(i)` gives `""`
  instead of `null`.
- `s.charCodeAt(i)` gives the UTF-16 unit and `s.codePointAt(i)` the whole
  character's number, `null` where there is none (JavaScript gives `NaN` and
  `undefined`). `String.fromCharCode(...units)` and
  `String.fromCodePoint(...points)` make a string of them, and stop the
  program for a number that is no character or for half of one.
- `includes(t)`, `startsWith(t)`, `endsWith(t)`, `indexOf(t)` and
  `lastIndexOf(t)` look for `t`; the last two give the position in UTF-16
  units, or `-1`. Each takes a second value, where to start looking (where the
  text ends for `endsWith`).
- `replace(part, to)` puts `to` in place of the first `part`, and
  `replaceAll(part, to)` of each one. `to` goes in as it is written, see
  [`replacement-as-written`](#replacement-as-written), or is a function that
  gets the part and returns the new text.
- `replace`, `replaceAll` and `split` take a pattern too, see
  [Regular expressions](#regular-expressions).
- `a.concat(b, c)` joins strings.
- `slice(start, end)` counts in UTF-16 units; both are optional, and a
  negative one counts from the end, as in JavaScript. `substring` and
  `substr` are refused, see [`slice-takes-parts`](#slice-takes-parts).
- `trim()`, `trimStart()` and `trimEnd()` remove what JavaScript calls white
  space, including line breaks, `\u00A0`, `\u3000` and `\uFEFF`.
- `split(sep)` gives a `string[]`, and `split(sep, n)` its first `n` parts;
  `split("")` gives one string per character. `xs.join(sep)` joins a `string[]`,
  with `","` when `sep` is left out.
- `encodeURIComponent(s)` writes a text as a part of a web address, with `%`
  and two digits for each byte of what may not stand there, and
  `decodeURIComponent(s)` reads one back, both as in JavaScript. A text with a
  `%` that is not followed by two digits, or whose bytes are no text, throws a
  `URIError`, see [Errors](#errors).
- `padStart(n, fill)` and `padEnd(n, fill)` fill to `n` UTF-16 units, with
  `" "` when `fill` is left out. `repeat(n)` repeats; a negative `n` traps,
  as JavaScript throws.
- A string holds at most 536,870,888 UTF-16 units, the most V8 allows.
  `+`, a template, `s += t`, `join`, `repeat`, `padStart`, `padEnd`,
  `toLowerCase` and `toUpperCase` stop the program when the result would be
  longer, where JavaScript throws.
- A string never holds half of a character outside the Basic Multilingual
  Plane, such as an emoji, which JavaScript stores as two units. `s[i]`, `at`,
  `charAt`, `slice`, `split("")`, `replaceAll("", t)`, `padStart` and `padEnd`
  trap where JavaScript would cut such a character in two. `for (const c of s)`
  and `[...s]` never do.
- `toLowerCase()` and `toUpperCase()` change case as JavaScript does, by
  Unicode's rules for every language at once: `"straße".toUpperCase()` is
  `"STRASSE"`, `"İ".toLowerCase()` is `"i̇"`, and a `Σ` at the end of a
  word becomes `ς`. The tables come from Node (`scripts/case_tables.mjs`),
  Unicode 17.
- `a.localeCompare(b)` gives `-1`, `0` or `1` for the order in which people
  sort names: `"résumé"` stands beside `"resume"` and `"apple"` before
  `"Zoe"`, where `<` goes by the number of each character. The order is the
  one that Unicode publishes for all languages at once (CLDR 48, Unicode 17),
  the same on every machine. Two spellings of one text, `é` as one character
  or as `e` and an accent, give `0`. Chinese characters go by their numbers,
  where Node sorts them by radical and stroke. A module that calls it holds
  the table of the order, about 140 KB, 65 KB compressed, and any other
  module holds nothing of it.
- `toLocaleLowerCase` and `toLocaleUpperCase` are rejected.

```ts example
export function label(n: i64, x: f64, on: boolean): string {
  let s = `Count: ${n}, rate ${x / 4.0}, ${on}`;
  s += "!";
  return s;
}
```

### `one-text-order`

In JavaScript `localeCompare` sorts by the language settings of the machine it
runs on, so two machines can sort one list differently. Here it has one order,
and takes no language and no options.

```ts reject one-text-order
export function sorted(names: string[]): string[] {
  return names.toSorted((a, b) => a.localeCompare(b, "ko"));
}
```

```ts fix one-text-order
export function sorted(names: string[]): string[] {
  return names.toSorted((a, b) => a.localeCompare(b));
}
```

### `replacement-as-written`

JavaScript reads `$$`, `$&`, `` $` `` and `$'` in the new text of `replace` and
`replaceAll` as commands, and `$1` and `$<name>` when they look for a pattern, so a price
can lose its `$`. Here the new text goes
in as it is, and one written with such a command is refused, since it would
not do what it does in JavaScript. A function gives a text made from the part: `"$2 $1"` is
`(found, a, b) => ` followed by `` `${b} ${a}` ``.

```ts reject replacement-as-written
export function quoted(s: string, word: string): string {
  return s.replaceAll(word, "<$&>");
}
```

```ts fix replacement-as-written
export function quoted(s: string, word: string): string {
  return s.replaceAll(word, (found) => `<${found}>`);
}
```

### `slice-takes-parts`

JavaScript has three ways to take a part of a string. `substring` swaps its
two positions when the first is larger and reads a negative one as `0`, and
`substr` takes a length. `slice(start, end)` is the one kept: a negative
position counts from the end, as it does for a list.

```ts reject slice-takes-parts
export function month(day: string): string {
  return day.substr(5, 2);
}
```

```ts fix slice-takes-parts
export function month(day: string): string {
  return day.slice(5, 5 + 2);
}
```

### `change-case-without-locale`

`toLocaleLowerCase` and `toLocaleUpperCase` follow the language settings of
the machine they run on: in Turkish, `"I"` becomes `"ı"`, elsewhere `"i"`.
Use `toLowerCase` and `toUpperCase`, which give the same text everywhere.

```ts reject change-case-without-locale
export function shout(n: i64): string {
  return `item ${n}`.toLocaleUpperCase();
}
```

```ts fix change-case-without-locale
export function shout(n: i64): string {
  return `item ${n}`.toUpperCase();
}
```

### `join-strings`

`join` puts together what a template can write: strings, numbers, decimals,
booleans, dates, errors and objects with a method `toString(): string`.
JavaScript writes any other object as `[object Object]` and a `null` as nothing;
here, say what each one is as text first.

```ts reject join-strings
type Row = { id: i64; name: string };

export function list(rows: Row[]): string {
  return rows.join(", ");
}
```

```ts fix join-strings
type Row = { id: i64; name: string };

export function list(rows: Row[]): string {
  return rows.map((r) => r.name).join(", ");
}
```

### `string-plus-string`

`+` joins two strings, and never turns a number into text by itself. Put the
number in a template.

```ts reject string-plus-string
export function count(n: i64): string {
  return "Count: " + n;
}
```

```ts fix string-plus-string
export function count(n: i64): string {
  return `Count: ${n}`;
}
```

### `template-scalars`

A string, a number, a `decimal`, a boolean or an error can be written as text,
in a template or with `String(x)`, and so can an object that has a method
`toString(): string`, which is called then. Write the fields of any other object
one by one.

```ts reject template-scalars
type Point = { x: i64; y: i64 };

export function show(x: i64): string {
  const p: Point = { x: x, y: 2 };
  return `at ${p}`;
}
```

```ts fix template-scalars
type Point = { x: i64; y: i64 };

export function show(x: i64): string {
  const p: Point = { x: x, y: 2 };
  return `at ${p.x},${p.y}`;
}
```

### `template-not-null`

A template does not print `null` or a missing value. Say what to print
instead with `??`.

```ts reject template-not-null
export function first(n: i64): string {
  const a: i64[] = [n];
  return `first ${a[1]}`;
}
```

```ts fix template-not-null
export function first(n: i64): string {
  const a: i64[] = [n];
  return `first ${a[1] ?? 0}`;
}
```

### `no-undefined`

A program never writes `undefined`: `null` stands for "no value", and
`== null` finds a value that is missing too. `tsw fix` writes `null` in
its place in a type, a value and a test, and in a field that may be left out
it writes `...(done ? { at } : {})` for `at: done ? at : undefined`. A `switch` names the values that are
there and leaves a missing one to `default`.

```ts reject no-undefined
export function first(n: i64): i64 {
  const xs: i64[] = [n];
  const v = xs[0];
  if (v === undefined) {
    return 0;
  }
  return v;
}
```

```ts fix no-undefined
export function first(n: i64): i64 {
  const xs: i64[] = [n];
  const v = xs[0];
  if (v == null) {
    return 0;
  }
  return v;
}
```

### `index-is-nullable`

`a[i]` can be past the end, so it is `T | null`: say what to use then,
`a[i] ?? 0`, or say with `!` that it is always there, `a[i]!`, which stops the
program at that place when it is not. `tsw fix` writes the `!` where the code
needs the element, also behind a variable that holds one:
`const [r, g] = parts;` and then `r! + g!`. It does the same for a value read
from a `Record`, `prices[name]! * 2`, and not for `map.get(name)` or for
`parseF64(text)`, whose `null` a program has to answer for.

`Number.isNaN`, `isInteger`, `isFinite` and `isSafeInteger` test a number, so
one that may be missing is tested first, and the fix keeps what the program
means. Text that is no number gives `null` from `parseF64` and `parseI64`, not
`NaN`: after `const v = parseF64(text)` the test `Number.isNaN(v)` is
`v === null`, and `!Number.isInteger(v)` is
`(v === null || !Number.isInteger(v))`.

```ts reject index-is-nullable
export function second(n: i64): i64 {
  const xs: i64[] = [n, n + 1];
  return xs[1] + 1;
}
```

```ts fix index-is-nullable
export function second(n: i64): i64 {
  const xs: i64[] = [n, n + 1];
  return (xs[1] ?? 0) + 1;
}
```

### `new-array`

`new Array<T>(n)` has `n` places that hold nothing yet, so it is a
`(T | null)[]`: a place is `null` until it is set, and each one that is read is
checked. Every loop and every method sees all of them. JavaScript calls such a
place a hole, which `map`, `forEach`, `filter` and `reduce` pass over and
which reads as `undefined`.

Where every place must hold a value, a `T[]`, fill the new list at once, make
each value from its place, or start empty and `push`. `xs.filter((x) => x !==
null)` gives the values that are set as a `T[]`.

`new Array(n)` takes `T` from the place that it goes to, and is refused where
nothing says it. The count is a whole number from 0 up, and another one stops
the program. `new Array(1, 2)` is written `[1, 2]`, and `Array(n)` without
`new` is written `new Array(n)`.

```ts reject new-array
export function squares(n: i64): i64[] {
  const out: i64[] = new Array(n);
  for (let i = 0; i < n; i++) {
    out[i] = i * i;
  }
  return out;
}
```

```ts fix new-array
export function squares(n: i64): i64[] {
  return Array.from({ length: n }, (_, i) => i * i);
}

export function seats(n: i64, names: string[]): string {
  const taken = new Array<string>(n);
  for (const name of names) {
    const free = taken.findIndex((x) => x === null);
    if (free >= 0) {
      taken[free] = name;
    }
  }
  return taken.map((x) => x ?? "-").join();
}

export function zeros(n: i64): i64[] {
  return new Array(n).fill(0);
}
```

### `fill-shares-nothing`

`fill` puts one value in every place. When that value is a list or an object
that can change, every place would hold the same one, and a change to one row
would show in all of them. Make a value for each place.

```ts reject fill-shares-nothing
export function grid(n: i64): i64[][] {
  const rows = new Array<i64[]>(n).fill([]);
  rows[0]?.push(1);
  return rows;
}
```

```ts fix fill-shares-nothing
export function grid(n: i64): i64[][] {
  const rows = Array.from<i64[]>({ length: n }, () => []);
  rows[0]?.push(1);
  return rows;
}
```

### `for-of-arrays`

`for-of` loops over an array, the characters of a string, a `Map`, a `Set` and
what `keys()`, `values()` and `entries()` give. It loops over an object whose
class has a generator without parameters named `*[Symbol.iterator]()`, and so
do `[...cache]`, `Array.from(cache)`, `new Set(cache)`, `f(...cache)` and
`yield* cache`: each calls it once and goes over what it gives. For anything
else, loop with an index.

```ts reject for-of-arrays
export function sum(n: i64): i64 {
  let total = 0;
  for (const i of n) {
    total += i;
  }
  return total;
}
```

```ts fix for-of-arrays
export function sum(n: i64): i64 {
  let total = 0;
  for (let i = 0; i < n; i++) {
    total += i;
  }
  return total;
}
```

```ts example
class Recent<T> {
  #kept: T[] = [];
  add(x: T): void {
    this.#kept.push(x);
    if (this.#kept.length > 3) {
      this.#kept.shift();
    }
  }
  *[Symbol.iterator](): Generator<T> {
    yield* this.#kept.toReversed();
  }
}

export function run(n: i64): string {
  const recent = new Recent<i64>();
  for (let i = 0; i < n % 100; i++) {
    recent.add(i);
  }
  let sum = 0;
  for (const x of recent) {
    sum += x;
  }
  return `${sum} ${[...recent].join()}`;
}
```

### `search-compares-values`

`includes` and `indexOf` compare as `===` does, so they find an object only
when the list holds that very one, and never one written on the spot. To find
one by its fields, say what matches with `some` or `findIndex`. They do not
search a list of decimals, dates or patterns.

```ts reject search-compares-values
type P = { x: i64; y: i64 };

export function has(n: i64): boolean {
  const ps: P[] = [{ x: 1, y: 2 }];
  return ps.includes({ x: n, y: 2 });
}
```

```ts fix search-compares-values
type P = { x: i64; y: i64 };

export function has(n: i64): boolean {
  const ps: P[] = [{ x: 1, y: 2 }];
  return ps.some(p => p.x === n && p.y === 2);
}
```

## Regular expressions

A pattern is written between slashes, as in JavaScript, and its type is
`RegExp`. It is checked and turned into code when the program compiles, so a
mistake in it is an error of the compiler, and a module holds code for its own
patterns. A pattern that comes as text while the program runs is read by
[`parseRegExp`](#patterns-that-come-as-text).

```ts example
const DAY = /^(\d{4})-(\d{2})(?:-(\d{2}))?$/;

export function month(text: string): string {
  const m = DAY.exec(text.trim());
  if (m === null) return "";
  const [, year, month, day] = m;
  return `${month}/${year}, day ${day ?? "?"}`;
}

export function slug(title: string): string {
  return title.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, "-").replace(/^-|-$/g, "");
}

export function links(text: string): string[] {
  const out: string[] = [];
  for (const m of text.matchAll(/\[(?<name>[^\]]+)\]\((?<to>[^)]+)\)/g)) {
    out.push(`${m[1]} at ${m.index} goes to ${m[2]}`);
  }
  return out;
}
```

- `p.test(s)` tells whether `s` has a match and `p.exec(s)` gives the first
  one, or `null`. `s.matchAll(p)` goes through every match, `s.match(p)` gives
  the texts of every match when `p` has the flag `g` and the first match when it
  has not, and `s.search(p)` the position of the first match, or `-1`.
- `s.replace(p, to)` puts `to` in place of the first match, and of every match
  with the flag `g`; `s.replaceAll(p, to)` takes a pattern with `g`. `to` is a
  text, which goes in as it is written, or a function that gets what matched,
  the text of each group, the position, the whole text and the named groups:
  `(found, year, month) => ...`. `s.split(p)` cuts the text at every match.
- A match, `RegExpExecArray`, is a readonly list: `m[0]` is all that matched and
  `m[1]` the text of the first group, or `null` when that group took no part.
  Where the pattern is known and the group always takes part, `m[1]` is a
  `string`. `m.index` is where it starts, `m.input` the text, and `m.groups` a
  readonly `Record` with the named groups that took part. `m.groups` may be
  missing, `m.groups?.year ?? ""`, and `m[1]` is shorter.
- `p.source`, `p.flags`, `p.global`, `p.ignoreCase`, `p.multiline`, `p.dotAll`,
  `p.unicode` and `p.sticky` tell how `p` is written, and `${p}` writes it whole.
- The flags are `g`, `i`, `m`, `s`, `u` and, beside `g`, `y`. With `gy` each
  match starts where the one before it ended, and the first one at the start of
  the text, so the matches end at the first character that does not fit. Positions count UTF-16 units, as
  for strings, but a pattern always reads whole characters, so
  `/^.$/.test("😀")` is `true` with and without `u`, which is so only with `u`
  in JavaScript. `\p{...}` follows Unicode 16.
- The time to look for a match grows evenly with the length of the text, and
  no text can make a pattern run for minutes, as `/^(a+)+$/` does in
  JavaScript on thirty letters and a `!`. The one part for which this cannot
  hold is a back-reference, `\1`: a pattern with one spends the budget of the
  run when it searches long, so a host that sets a budget can stop it.
- A pattern and a match do not cross to the host; their texts do, see
  [`stays-in-program`](#stays-in-program).

A loop over the matches of a pattern with `gy` cuts a formula, a query or
another small language into its words, and where the last match ended tells
whether all of the text was read:

```ts example
export function words(text: string): string[] {
  const out: string[] = [];
  let end = 0;
  for (const m of text.matchAll(/\s*(\d+|[a-z]+|[-+*\/()])/gy)) {
    out.push(m[1]);
    end = m.index + m[0].length;
  }
  if (end < text.trimEnd().length) {
    throw new Error(`"${text.slice(end).trim()}" is not expected at ${end}`);
  }
  return out;
}
```

### Patterns that come as text

`parseRegExp(text, flags)` reads a pattern that a person typed or a file holds.
It gives `{ ok: true; pattern }`, or `{ ok: false; error }` where `error` says
what is wrong and at which character, so a program uses the pattern only after
it has looked at `ok`.

```ts example
export function matches(lines: string[], typed: string): string {
  const read = parseRegExp(typed, "i");
  if (!read.ok) return read.error;
  return lines.filter((line) => read.pattern.test(line)).join("\n");
}
```

- `matches(lines, "(a|b")` gives `character 1: no ')' closes this '('`.
- The flags may be left out. The pattern is an ordinary `RegExp`, takes the same
  syntax as a written one and gives the same matches, and a search with it takes
  time in step with the length of the text in the same way.
- Its groups are not known when the program compiles, so `m[1]` is always
  `string | null`, a function given to `replace` gets only the text found, and a
  wrong flag, as for `test` with `g`, is an error that the
  program can catch.
- A pattern has at most 2,000 groups, 100 inside one another, and 4,000 parts
  once its repeats are written out, and a larger one is refused, so reading one
  that somebody made to be slow ends quickly.
- A written pattern is several times faster to search with, and a module that
  calls `parseRegExp` holds the reader and the tables of `\p{...}`, about 65 KB.

### `regex-in-program`

`new RegExp(text)` throws when the text is no pattern, which a program easily
forgets, and `new RegExp("a+")` hides a mistake that the compiler could show.
Write a known pattern between slashes, and read one that comes as text with
[`parseRegExp`](#patterns-that-come-as-text), which gives the reason when it is
wrong. To look for a text, `includes`, `indexOf`, `split` and `replaceAll` take
it as it is, with nothing to escape.

```ts reject regex-in-program
export function hidden(text: string): string {
  return text.replace(new RegExp("\\d+", "g"), "***");
}
```

```ts fix regex-in-program
export function hidden(text: string): string {
  return text.replace(/\d+/g, "***");
}
```

### `regex-no-memory`

In JavaScript a pattern with the flag `g` remembers where its last match
ended, and `test` and `exec` go on from there: the same call on the same text
gives `true` the first time and `false` the second. Here a pattern remembers
nothing, so `test` and `exec` take one without `g`, and `lastIndex` is not
there. `matchAll` goes through every match.

```ts reject regex-no-memory
const DIGIT = /\d/g;

export function hasDigit(text: string): boolean {
  return DIGIT.test(text);
}
```

```ts fix regex-no-memory
const DIGIT = /\d/;

export function hasDigit(text: string): boolean {
  return DIGIT.test(text);
}
```

The usual loop over the matches of a text,
`while ((m = pattern.exec(text)) !== null)`, is one over `matchAll`, and `tsw fix`
writes it when nothing but the loop uses `m` and the loop changes neither
`pattern` nor `text`:

```ts example
export function numbers(text: string): string[] {
  const pattern = /\d+/g;
  const found: string[] = [];
  for (const m of text.matchAll(pattern)) {
    found.push(m[0]);
  }
  return found;
}
```

A function that calls `test` or `exec` on a pattern it is given takes only
patterns without `g`, and the error is where one with `g` is passed. A pattern
that comes another way, out of a list for one, is looked at when the program
runs: `test` and `exec` throw an `Error` when it has the flag `g`.

### `regex-needs-g`

`matchAll` and `replaceAll` go through every match, and JavaScript throws when
their pattern has no flag `g`. For a pattern that comes from elsewhere, a
parameter for one, they throw an `Error` here too. The flag `y` alone makes a
pattern remember its place in JavaScript, so it stands beside `g`, `/.../gy`,
where the walk over the matches keeps the place.

```ts reject regex-needs-g
export function words(text: string): i64 {
  return [...text.matchAll(/\w+/)].length;
}
```

```ts fix regex-needs-g
export function words(text: string): i64 {
  return [...text.matchAll(/\w+/g)].length;
}
```

### `match-knows-its-pattern`

`match` gives a list of texts for a pattern with `g` and one match for a
pattern without it, so the type of its result depends on the pattern. For a
pattern that is not known where `match` is called, use `exec` or `matchAll`,
whose results have one type. A function given to `replace` gets one value for
each group, so it takes them only from a known pattern.

```ts reject match-knows-its-pattern
function count(text: string, p: RegExp): i64 {
  return text.match(p)?.length ?? 0;
}

export function words(text: string): i64 {
  return count(text, /\w+/g);
}
```

```ts fix match-knows-its-pattern
function count(text: string, p: RegExp): i64 {
  return [...text.matchAll(p)].length;
}

export function words(text: string): i64 {
  return count(text, /\w+/g);
}
```

### `match-has-group`

A match has one text for each group of its pattern, after the whole match at
`0`. A place past them is always missing.

```ts reject match-has-group
export function area(phone: string): string {
  const m = /^\d{3}-/.exec(phone);
  return m === null ? "" : m[1];
}
```

```ts fix match-has-group
export function area(phone: string): string {
  const m = /^(\d{3})-/.exec(phone);
  return m === null ? "" : m[1];
}
```

### `split-without-groups`

JavaScript's `split` puts what each group of the pattern matched between the
parts, so a pair of parentheses adds values to the list. Group with `(?:...)`,
which keeps nothing.

```ts reject split-without-groups
export function parts(text: string): string[] {
  return text.split(/\s*(,|;)\s*/);
}
```

```ts fix split-without-groups
export function parts(text: string): string[] {
  return text.split(/\s*(?:,|;)\s*/);
}
```

### `regex-well-formed`

The compiler reads the pattern, so a parenthesis that nothing closes is an
error in the program. So is an escape that means nothing: JavaScript takes
`\h` for the letter `h`, `\Z` for `Z` and `{,3}` for those four characters
when the pattern has no flag `u`, which other languages do not.

```ts reject regex-well-formed
export function indent(line: string): i64 {
  return line.search(/[^\t ]\Z/);
}
```

```ts fix regex-well-formed
export function indent(line: string): i64 {
  return line.search(/[^\t ]$/);
}
```

### `regex-needs-u`

`\p{L}` is any letter only with the flag `u`. Without it, JavaScript looks for
the text `p{L}`.

```ts reject regex-needs-u
export function letters(text: string): string {
  return text.replace(/[^\p{L}]/g, "");
}
```

```ts fix regex-needs-u
export function letters(text: string): string {
  return text.replace(/[^\p{L}]/gu, "");
}
```

### `regex-left-out`

Some parts of JavaScript's patterns are not in the language: the flags
`d` and `v`, flags for a part of a pattern (`(?i:a)`), two groups of one name, a
back-reference together with the flag `i`, and half of a character
(`\ud83d`), which no string holds.

```ts reject regex-left-out
export function command(line: string): string {
  const m = /^\/(\w+)/d.exec(line);
  return m === null ? "" : m[1];
}
```

```ts fix regex-left-out
export function command(line: string): string {
  const m = /^\/(\w+)/.exec(line);
  return m === null ? "" : m[1];
}
```

### `regex-size`

A repeat of a part with a choice in it is written out as many times as it says,
so one of a large count would make a large module. One character or class
repeated, such as `\d{1,5000}`, is counted and costs nothing. A pattern has at
most 2,000 groups, of which 100 inside one another.

```ts reject regex-size
export function hex(text: string): boolean {
  return /^(?:[0-9a-f]{2} ?){4000}$/.test(text);
}
```

```ts fix regex-size
export function hex(text: string): boolean {
  return /^(?:[0-9a-f]{2} ?)+$/.test(text) && text.replaceAll(" ", "").length === 8000;
}
```

## Object types

- An object type is `type P = { x: i64; y: i64 }` or an `interface`, or it is
  written in place: `function area(s: { w: f64; h: f64 }): f64`. An object
  literal with no type in its place has the type of its fields:
  `const box = { w, h };`. A field that holds `null` or an empty array needs a
  written type.
- `interface Note extends Titled, Dated { body: string }` has the fields of
  the types it extends too. A field written again keeps its type.
- Two object types with the same fields are the same type, whatever their
  names and the order of the fields. An object with more fields goes where
  fewer are asked, and it stays the same object: a change made there is seen
  here. A literal written in place has the fields of its type and no others.
- A field that can be set there has the same type on both sides. TypeScript
  lets `{ note: string }` go to `{ note: string | null }`, where `null` could
  be put into it. tsw takes it only where the field, or the whole object, is
  `readonly`: `function show(x: { readonly note: string | null })`. In the
  same way a `{ id: i64; name: string }[]` goes to `readonly { id: i64 }[]`
  and not to `{ id: i64 }[]`.
- A class instance goes where an object type asks for its public fields and
  methods.
- An object type may ask for a method, `area(): f64`, in an `interface` or a
  `type`. A class gives it with a method of that name, and an object with a
  function, `{ area: () => 1 }` or `{ area() { return 1; } }`. A call of it,
  `s.area()`, runs the method of the class that made the object. A method may
  take fewer parameters than the type gives it, and may give an `i64` where
  the type says `i64 | null`. A field that holds a function, `area: () => f64`,
  is another thing: a class instance does not go there, since the function
  would be read without its object.
- A method that an object writes has no `this`, see
  [`object-methods`](#object-methods). An object type with a method stays in
  the program.
- A union of object types, `type Item = File | Folder`, holds one of its
  members. One field tells them apart, with a string literal, `true` or
  `false` of its own in each member: `kind`, `type`, `ok` or any other name.
  Members are written in place, named, or unions themselves.
- The members may also have no such field, when each has a field that the
  others lack: `type Rule = Test | { and: Rule[] } | { or: Rule[] }`. Then
  `"and" in rule` says which member it is. An object belongs to one of them, so
  one with the fields of two is refused, see
  [`one-member-at-a-time`](#one-member-at-a-time).
- A test of that field, or with `in`, says which member it is, in `if`, `? :`, `&&` and
  `switch`, as in TypeScript. Before a test, a field that every member has can
  be read: with another type in each, `string` in one and `i64` in another, it
  is a `string | i64`. It can be set when it has the same type in all of them.
- A member goes where the union is asked, and so does a union with fewer
  members.
- `{ ...a, x: 1 }` is a new object with the fields of `a` and `x`, and
  `{ ...a, ...b }` takes the fields of `b` over those of `a`. A copy is
  shallow. A union is copied after a test says which member it is.
- A field may be left out when it is written `due?: string`, see
  [Missing values](#missing-values).
- `p["x"]` is `p.x`. `p[key]` reads the field that `key` names, and `p[key] =
  v` sets it, when the type of `key` holds only names of fields of `p`:
  `keyof P`, a string union, or an `as const` list's member. What it reads has
  the types of all the fields it may be, and the fields it may set share one
  type. A method is called by its name. See [`key-of-object`](#key-of-object).
- Rows that hold the same fields go together, in a table read by key, a list, a
  condition or the results of a function: in `{ free: { price: 0 }, pro: {
  price: 9.5 } } as const` every `price` is a `number`, since one of them is
  not whole. A table whose type is written keeps that type.

```ts example
interface Entry {
  readonly name: string;
}

interface File extends Entry {
  type: "file";
  size: i64;
}

interface Folder extends Entry {
  type: "folder";
  items: Item[];
}

type Item = File | Folder;
type Saved = { ok: true; count: i64 } | { ok: false; reason: string };

function size(item: Item): i64 {
  if (item.type === "file") {
    return item.size;
  }
  return item.items.reduce((sum, x) => sum + size(x), 0);
}

function names(all: readonly { readonly name: string }[]): string {
  return all.map((x) => x.name).join(", ");
}

function save(all: Item[], limit: i64): Saved {
  if (all.length > limit) {
    return { ok: false, reason: `${names(all)} is too much` };
  }
  return { ok: true, count: all.length };
}

export function run(n: i64): string {
  const note: File = { type: "file", name: "note", size: n };
  const { type, ...rest } = note;
  const all: Item[] = [
    note,
    { ...note, name: `copy of ${rest.name}` },
    { type: "folder", name: "old", items: [note] },
  ];
  const saved = save(all, n);
  return saved.ok ? `${saved.count} saved` : saved.reason;
}
```

```ts example
type Size = "small" | "large";
type Box = { left: i64; right: i64; name: string };

const PIXELS = { small: 12, large: 20 } satisfies Record<Size, i64>;

export function grown(size: Size, by: i64): i64 {
  const box: Box = { left: 1, right: 2, name: "box" };
  for (const side of ["left", "right"] as const) {
    box[side] += by;
  }
  return PIXELS[size] + box.left * box.right;
}
```

```ts example
type Test = { field: string; min: i64 };
type Rule = Test | { and: Rule[] } | { or: Rule[] } | { not: Rule };

function shown(rule: Rule): string {
  if ("and" in rule) return `(${rule.and.map(shown).join(" and ")})`;
  if ("or" in rule) return `(${rule.or.map(shown).join(" or ")})`;
  if ("not" in rule) return `not ${shown(rule.not)}`;
  return `${rule.field} >= ${rule.min}`;
}

export function run(min: i64): string {
  const old: Rule = { field: "age", min };
  return shown({ or: [old, { not: { and: [old, { field: "size", min: 2 }] } }] });
}
```

### `in-asks-a-member`

`"and" in rule` asks which member of a union an object is, so it stands where
some members always have the field and the others never do. Where all have it, or
none, the answer is always the same. A field that may be left out, `due?:
string`, is asked for its value, `x.due != null`: in JavaScript an object may
have such a field and `undefined` in it. A union with a field like `kind` is told
apart by it, and a value that may be `null` is asked for that first.

```ts reject in-asks-a-member
type Note = { text: string; due?: string };

export function late(note: Note): boolean {
  return "due" in note;
}
```

```ts fix in-asks-a-member
type Note = { text: string; due?: string };

export function late(note: Note): boolean {
  return note.due != null;
}
```

### `one-member-at-a-time`

An object with more fields goes where fewer are asked, and it keeps them all. So
an object that goes into a union like `{ user: string } | { team: string }` could
have both `user` and `team`, a test with `in` would be right for both, and the
one that comes first in the program would win. The compiler follows each object
from the place that makes it to such a union, through variables, lists and
functions, and refuses one with the fields of two members. Make a new object
there with the fields of the one that is meant.

```ts reject one-member-at-a-time
type Owner = { user: string } | { team: string };
type Member = { user: string; team: string };

function shown(owner: Owner): string {
  return "user" in owner ? owner.user : `team ${owner.team}`;
}

export function run(): string {
  const ann: Member = { user: "ann", team: "red" };
  return shown(ann);
}
```

```ts fix one-member-at-a-time
type Owner = { user: string } | { team: string };
type Member = { user: string; team: string };

function shown(owner: Owner): string {
  return "user" in owner ? owner.user : `team ${owner.team}`;
}

export function run(): string {
  const ann: Member = { user: "ann", team: "red" };
  return shown({ user: ann.user });
}
```

### `key-of-object`

An object has the fields that its type names, so a key may read or set one only
when its type says which names it may be. A `string` may be any text: a
`Record` or a `Map` finds a value by one, and says when there is none. Fields
of different types are set by their names, since one value does not fit them all.
A copy with one field changed names it the same way, `{ ...counts, [op.kind]: 1 }`.

```ts reject key-of-object
const PIXELS = { small: 12, large: 20 };

export function pixels(size: string): i64 {
  return PIXELS[size];
}
```

```ts fix key-of-object
const PIXELS = { small: 12, large: 20 };

export function pixels(size: keyof typeof PIXELS): i64 {
  return PIXELS[size];
}
```

## Tuples

- `[string, i64]` is a tuple: a fixed number of values, each with a type of
  its own. `[key: string, count: i64]` names them for the reader. It is
  written `["a", 1]` where a tuple is asked for, and a list with no type in
  its place, `const xs = [1, 2]`, is a list as in TypeScript.
- `t[0]` with a number written in place reads one value with its own type,
  never `null`, and `t[1] = 5` and `t[1]++` change it. `const [key, count] =
  t` names them all, in a loop, `for (const [key, count] of pairs)`, and in a
  function's parameter, `pairs.map(([key]) => key)`, too. `t.length` is the
  number of values.
- `readonly [string, i64]` does not change, and takes a `[string, i64]` too.
  `[x, y] as const` is one.
- A generic function that asks for tuples finds their types in a list, or in
  what an arrow gives: for `function find<V>(all: [string, V][], key:
  string)`, `find([["a", 1], ["b", 2]], "b")` and `find(rows.map((r) =>
  [r.id, r]), "x")` need no types written.
- Where only reading is asked, a tuple is read as a list of its values: in
  `for (const x of t)`, `[...t]`, `Math.max(...t)` and `new Set(t)`, and by the
  methods that leave a list as it is, `t.map(f)`, `t.join()`, `t.includes(x)`,
  `t.reduce(f, 0)`. Values of several kinds give a list of a union,
  `(string | i64)[]`, and a whole number beside a `number` becomes one. A
  method that would have to keep it as a list, `flatMap`, `findLast`,
  `reduceRight` or `entries`, takes a copy, `[...t].entries()`.
- `t[i]` with a place that is worked out gives such a value or `null`, as a
  list does. `const [first, ...rest] = t` makes `rest` a tuple of the others.
- `xs.map(f) as [i64, i64]` makes a tuple of a new list, and stops the program
  when the list has another number of values. A list that has a name is copied,
  `[...xs] as [i64, i64]`, since a tuple is kept in another form than a list.
- A tuple crosses to the host as a tuple, see
  [Values that cross to the host](#values-that-cross-to-the-host).

```ts example
type Row = { id: string; count: i64 };
type Entry = [id: string, row: Row];

function find<V>(all: readonly [string, V][], key: string): V | null {
  for (const [k, v] of all) {
    if (k === key) return v;
  }
  return null;
}

function span(xs: number[]): [low: number, high: number] {
  return [Math.min(...xs), Math.max(...xs)];
}

export function run(n: i64): string {
  const rows: Row[] = [{ id: "a", count: n }, { id: "b", count: 2 }];
  const entries: Entry[] = rows.map((r) => [r.id, r]);
  const [low, high] = span([1, 2.5, n]);
  const found = find(entries, "b")?.count ?? 0;
  const size = find([["small", 1], ["large", 10]], "large") ?? 0;
  const color: [i64, i64, i64] = [n, 128, 255];
  const half = color.map((part) => idiv(part, 2)) as [i64, i64, i64];
  return `${found} ${size} ${high - low} ${half.join()}`;
}
```

### `tuple-values`

A tuple is written with each of its values in order, as many as its type has,
and keeps them there: `push` would change how many there are, and `sort`
moves them, so both ask for a list, `T[]`, or for a copy, `[...t].sort()`.

```ts reject tuple-values
export function size(w: i64, h: i64): i64 {
  const box: [i64, i64, i64] = [w, h];
  return box[0] * box[1];
}
```

```ts fix tuple-values
export function size(w: i64, h: i64): i64 {
  const box: [i64, i64, i64] = [w, h, 1];
  return box[0] * box[1] * box[2];
}
```

### `tuple-index`

Each value of a tuple has its own type, so the compiler must know which one is
set: `t[0] = x` with a number written in place, one the tuple has. Values that
are set by a counted place share one type, and belong in a list.

```ts reject tuple-index
export function raise(i: i64): i64 {
  const steps: [i64, i64, i64] = [1, 5, 10];
  steps[i] = 20;
  return steps[0];
}
```

```ts fix tuple-index
export function raise(i: i64): i64 {
  const steps: i64[] = [1, 5, 10];
  steps[i] = 20;
  return steps[0]!;
}
```

## Maps and sets

- `new Map<string, i64>()` finds a value by its key, and `new Set<string>()`
  holds each value once. Both keep the order in which keys were first put in,
  as in TypeScript, and find a key without going through the others.
- `new Map(pairs)` and `new Set(values)` take a list, a string, another
  collection or what one gives, and find their types in it: `new
  Map(rows.map((r) => [r.id, r]))`, `new Set([...a, ...b])`. `new Map(m)` is
  a copy. With nothing in it, write the types, or give the place a type.
- A `Map` has `get`, `has`, `set`, `delete`, `clear`, `size`, `keys`,
  `values`, `entries` and `forEach`. `m.get(key)` is `V | null`, `null` when
  the key is not there. `Map.groupBy(rows, (r) => r.kind)` puts the rows of
  each kind in a list.
- A `Set` has `has`, `add`, `delete`, `clear`, `size`, `values`, `keys`,
  `entries` and `forEach`, and `union`, `intersection`, `difference`,
  `symmetricDifference`, `isSubsetOf`, `isSupersetOf` and `isDisjointFrom`
  with another set.
- `for (const [key, value] of m)`, `for (const x of s)` and `for (const [i, x]
  of xs.entries())` go through them, and `[...m.values()]`, `Array.from(m,
  ([key]) => key)` and `Math.max(...m.values())` take all of what one gives.
  What is put in during a loop is seen by it, and what is taken out is not.
  `m.values()` gives an iterator, whose `next()` is `{ done: false; value }`
  or `{ done: true }`: it has no `map`, so make a list first.
- `const [oldest] = m` takes the first entry of a map, `const [first] = s` the
  first value of a set and `m.keys().next().value` the first key, each `null`
  when there is none. None of them goes over the rest. Where the values may be
  `null` themselves, test `done` before `value` is read.
- `ReadonlyMap<K, V>` and `ReadonlySet<T>` have only what reads, and take a
  `Map` and a `Set` too.
- A module constant can be one: `const STOP = new Set(["the", "a"])`. It is
  made when the program is compiled.

```ts example
type Row = { id: string; kind: string; count: i64 };

const HIDDEN = new Set(["draft", "deleted"]);

function total(counts: ReadonlyMap<string, i64>): i64 {
  let sum = 0;
  for (const n of counts.values()) {
    sum += n;
  }
  return sum;
}

export function run(n: i64): string {
  const rows: Row[] = [
    { id: "a", kind: "open", count: n },
    { id: "b", kind: "draft", count: 2 },
    { id: "c", kind: "open", count: 3 },
  ];
  const counts = new Map<string, i64>();
  for (const r of rows) {
    if (!HIDDEN.has(r.kind)) {
      counts.set(r.kind, (counts.get(r.kind) ?? 0) + r.count);
    }
  }
  const byId = new Map(rows.map((r) => [r.id, r]));
  const kinds = [...counts.keys()].join(",");
  return `${kinds} ${total(counts)} ${byId.get("b")?.count ?? 0}`;
}
```

### `keys-are-values`

A key of a `Map` and a value of a `Set` is a number, a string or a boolean, or
an object, a list or a function, which is found with `===`, only by being the
very same one. A decimal, a date, a pattern and an `unknown` are no keys, so
use the text of a date, or what tells one from another.

```ts reject keys-are-values
export function count(days: string[]): i64 {
  const seen = new Set<Temporal.PlainDate>();
  for (const day of days) {
    seen.add(Temporal.PlainDate.from(day));
  }
  return seen.size;
}
```

```ts fix keys-are-values
export function count(days: string[]): i64 {
  const seen = new Set<string>();
  for (const day of days) {
    seen.add(`${Temporal.PlainDate.from(day)}`);
  }
  return seen.size;
}
```

## Generators

- `function*` makes a generator, which gives its values one at a time: each
  `yield x;` hands `x` to the loop that asked and waits there until the loop
  asks again. A method of a class can be one too, `*items() { ... }`, and so
  can a function inside another one.
- Its type is `Generator<T>`, with the type of what it gives. It may be left
  out when a `yield` says it.
- `yield* xs;` gives everything that a list, a text, a map, a set or another
  generator gives. A plain `return;` ends it. Each value then goes up through
  every generator around the one that gave it, so over a deep tree with many
  values a plain function that fills a list is faster.
- `for (const x of g)`, `[...g]`, `Array.from(g)` and `new Set(g)` go over
  one, `const [first] = g` takes its first value, and `g.next()` gives
  `{ done: false; value }` or `{ done: true }`, whose `value` is `T | null`
  before a test.
  Each goes on from where the last one stopped. For a method of a list, make
  a list first, `[...g].map(...)`.
- Nothing in a generator runs until the first value is asked for, and a
  generator that never ends is fine while its loop does.
- A loop that leaves early, with `break`, `return` or an error, ends the
  generator, and its `finally` blocks run. One that is asked only with
  `next()` and then dropped stays where it is.
- A class says what a loop over its objects goes through with a generator
  named `*[Symbol.iterator]()`, see
  [`for-of-arrays`](#for-of-arrays).
- A generator only gives: `yield` has no value, `return` takes none, and
  there is no `async function*`.
- A generator stays in the program: the host gets a list, `[...g]`.

```ts example
type Folder = { name: string; size: i64; inside: Folder[] };

function* all(f: Folder): Generator<Folder> {
  yield f;
  for (const g of f.inside) {
    yield* all(g);
  }
}

function* pages(size: i64): Generator<i64> {
  let from = 0;
  while (true) {
    yield from;
    from += size;
  }
}

export function run(n: i64): string {
  const inner: Folder = { name: "b", size: n, inside: [] };
  const top: Folder = { name: "a", size: 1, inside: [inner] };
  let size = 0;
  for (const f of all(top)) {
    size += f.size;
  }
  const starts: i64[] = [];
  for (const from of pages(10)) {
    if (from > 30) {
      break;
    }
    starts.push(from);
  }
  return `${size} ${[...all(top)].map((f) => f.name).join()} ${starts.join()}`;
}
```

### `generator-type`

Calling a `function*` gives a generator, so that is its type. What a
generator in TypeScript may return and be given has no place here, so the
type has one part.

```ts reject generator-type
function* evens(n: i64): i64[] {
  for (let i = 0; i < n; i += 2) {
    yield [i];
  }
}

export function run(n: i64): i64 {
  return [...evens(n)].length;
}
```

```ts fix generator-type
function* evens(n: i64): Generator<i64[]> {
  for (let i = 0; i < n; i += 2) {
    yield [i];
  }
}

export function run(n: i64): i64 {
  return [...evens(n)].length;
}
```

### `yield-alone`

`yield x;` is a statement: the loop that takes `x` gives nothing back, and
it never sees a value after `return`. What a generator needs to know, it
takes as a parameter.

```ts reject yield-alone
function* count(): Generator<i64> {
  let n = 0;
  while (true) {
    const step = yield n;
    n += step;
  }
}

export function run(): i64 {
  return count().next().done ? 0 : 1;
}
```

```ts fix yield-alone
function* count(step: i64): Generator<i64> {
  let n = 0;
  while (true) {
    yield n;
    n += step;
  }
}

export function run(): i64 {
  return count(2).next().done ? 0 : 1;
}
```

### `generator-has-a-name`

A generator is a function or a method of a class. It is not written in place
as a value or in an object literal.

```ts reject generator-has-a-name
export function run(n: i64): i64 {
  const twice = function* (): Generator<i64> {
    yield n;
    yield n;
  };
  return [...twice()].length;
}
```

```ts fix generator-has-a-name
export function run(n: i64): i64 {
  function* twice(): Generator<i64> {
    yield n;
    yield n;
  }
  return [...twice()].length;
}
```

### `no-async-generator`

A generator does not wait. Let the caller ask for one part after another, or
give the whole list.

```ts reject no-async-generator
declare function loadNum(k: i64): Promise<i64>;

async function* loaded(n: i64) {
  for (let i = 0; i < n; i++) {
    yield await loadNum(i);
  }
}

export async function run(n: i64): Promise<i64> {
  return n;
}
```

```ts fix no-async-generator
declare function loadNum(k: i64): Promise<i64>;

function* keys(n: i64): Generator<i64> {
  for (let i = 0; i < n; i++) {
    yield i;
  }
}

export async function run(n: i64): Promise<i64> {
  let sum = 0;
  for (const k of keys(3)) {
    sum += await loadNum(k);
  }
  return sum + n;
}
```

## Records

- `Record<string, i64>` holds a value for each key that the program puts in,
  and `{ [name: string]: i64 }` and `interface Hours { [name: string]: i64 }`
  are other ways to write it. `r[key]` and
  `r.name` are `i64 | null`, `null` when the key is not there. `r[key] = v`
  puts a value in, `delete r[key]` takes one out, and
  `Object.hasOwn(r, key)` asks for a key. A record has only the keys that were
  put in, so `r["constructor"]` is `null`, where JavaScript finds a function
  that every object has.
- `Record<Status, i64>`, whose keys are a string union, has a value for every
  key: the object that makes one names them all, `r[status]` is `i64` and
  nothing is taken out. The place of each key is known when the program is
  compiled, so nothing is searched for.
- `Record<1 | 2 | 3, string>` does the same for a union of whole numbers:
  `{ 1: "low", 2: "mid", 3: "high" }`, `r[level]`, `r[1]`, and `[-1]: v` for a
  number below zero. `Object.keys` and `Object.entries` give such a key as
  text, `"1"`, as in TypeScript.
- `` Record<`${number}-${number}`, i64> ``, whose keys are a [text type](#text-types),
  is a `Record<string, i64>` whose keys all have the form: `r[month]` is
  `i64 | null`, and a key without the form is an error.
- `Partial<Record<Status, i64>>` may leave keys out: `r[status]` is a value
  that may be missing.
- `r[key] += 1` counts only in a record that has a value for every key. In the
  others the key may not be there yet, so say what it starts from: `r[key] =
  (r[key] ?? 0) + 1`, or `r[key] ??= 0`.
- `{ ...r }` is a copy, and `{ ...defaults, ...changes, [key]: v }` puts one
  over another. It may go into a record whose values take those of `r`: a
  `Record<string, i64>` is copied into a `Record<string, number>` or a
  `Record<string, unknown>`. A key worked out while the program runs, `[key]: v`, is only
  for a record.
- `Object.keys(r)`, `Object.values(r)` and `Object.entries(r)` give lists, and
  `for (const [key, v] of Object.entries(r))` goes through them. The order is
  that of TypeScript: keys that are whole numbers come first, from the
  smallest, then the others as they were put in.
- The three also list the fields of a constant object, `const PLAN = { free: 0,
  pro: 12 } as const` at the top of a file or one inside it, `PLANS.team`: its
  fields are known when the program compiles. `Object.keys(PLAN)` is a
  `("free" | "pro")[]`, `Object.values(PLAN)` a list of what the fields hold, and
  `const ALL = Object.values(PLAN)` is a constant too.
- `Object.fromEntries(pairs)` makes a `Record<string, V>` of a list or a
  `Map`, and `Object.groupBy(rows, (r) => r.kind)` a `Partial<Record<K, T[]>>`.
- `Readonly<Record<string, i64>>` does not change. A module constant can be a
  record, and is made when the program is compiled.
- For keys that are any number or a boolean, and for a table that changes all the
  time, use a `Map`.

```ts example
type Status = "open" | "held" | "done";
type Row = { id: string; status: Status; hours: i64 };

const LABEL: Record<Status, string> = { open: "Open", held: "On hold", done: "Done" };

export function run(n: i64): string {
  const rows: Row[] = [
    { id: "a", status: "open", hours: n },
    { id: "b", status: "done", hours: 2 },
    { id: "c", status: "open", hours: 3 },
  ];
  const hours: Record<Status, i64> = { open: 0, held: 0, done: 0 };
  const words: Record<string, i64> = {};
  for (const r of rows) {
    hours[r.status] += r.hours;
    words[r.id] = (words[r.id] ?? 0) + 1;
  }
  const lines = Object.entries(hours).map(([status, h]) => `${LABEL[status]}: ${h}`);
  return `${lines.join(", ")} (${Object.keys(words).length})`;
}
```

```ts example
const PLANS = {
  free: { price: 0, seats: 1 },
  pro: { price: 9.5, seats: 5 },
} as const;
type Plan = keyof typeof PLANS;

const NAMES = Object.keys(PLANS);

export function cheapest(seats: i64): string {
  let best: Plan | null = null;
  for (const [plan, row] of Object.entries(PLANS)) {
    if (row.seats >= seats && (best === null || row.price < PLANS[best].price)) {
      best = plan;
    }
  }
  const total = Object.values(PLANS).reduce((sum, row) => sum + row.price, 0);
  return `${best ?? "none"} of ${NAMES.join("/")}, ${total} together`;
}
```

### `record-keys`

The keys of a `Record` are strings, a string union, a [text type](#text-types)
or a union of whole numbers. For other keys use a `Map`, which keeps them as
they are. A type of keys that names some texts and has a form too,
`` "none" | `slot${i64}` ``, is for a `Partial<Record<K, V>>`: a named key would
always be there, and one of a form may be missing.

`Object.keys`, `values` and `entries` take a record or a module constant. Any
other object may hold more fields than its type says, and so may a constant
that is another one under a narrower type. There the list would not be what the
type tells, so name the fields, or write the object as a `Record`.

```ts reject record-keys
export function run(ids: i64[]): i64 {
  const seen: Record<i64, boolean> = {};
  for (const id of ids) {
    seen[id] = true;
  }
  return Object.keys(seen).length;
}
```

```ts fix record-keys
export function run(ids: i64[]): i64 {
  const seen = new Map<i64, boolean>();
  for (const id of ids) {
    seen.set(id, true);
  }
  return seen.size;
}
```

## Missing values

- `due?: string` in an object type or a class is a field that may be left
  out, and `max?: i64` a parameter that a call may leave out. A value that is
  left out is missing.
- `p?.name`, `xs?.[0]`, `p?.size()` and `onDone?.(n)` read or call only when
  the value before the `?` is there. When it is `null` or missing, the whole chain
  stops there and gives a missing value: in `p?.next.name`, `next` is not read
  either, and in `p?.add(cost())`, `cost` is not called.
- A missing value is read with `??` or `!= null`: `p?.name ?? "none"`,
  `if (t.due != null)`. One that cannot be a number or a string is a condition
  as it is, `if (p?.next)`. TypeScript gives it the type `undefined`, so error messages call it `string | undefined`, and
  `!== null` does not find it, see [`missing-is-not-null`](#missing-is-not-null).
- A test on a chain says that all of it is there: after
  `if (p?.next?.kind === "file")` the code reads `p.next.size`, and
  `switch (p?.kind)` does the same in each `case`.
- Where a `T | null` is wanted, write `p?.name ?? null`. The other way round,
  `null` does not go into a field written with `?`: leave the field out. A
  field that the program empties again later is `T | null`.
- In `{ ...base, ...patch }`, a field that `patch` leaves out keeps the value
  of `base`, so `patch: { title?: string; due?: string }` changes some of the
  fields. The field is always there when `base` always has it. A field that
  was given a missing value, as in `{ due: p?.due }`, is a field left out: JavaScript
  would put its `undefined` over the value of `base`, against the type that
  TypeScript gives the result.
- A spread copies the fields that the type of the value names. An object may
  have more, when a wider one was given to a place that asks for fewer fields:
  JavaScript would copy those as well, and tsw does not.
- An object is made with room for the fields that may be left out, so
  `{ title: string }` does not go where `{ title: string; due?: string }` is
  wanted. A literal and a copy do: `show({ ...row })`.
- The host's types say `?` too: a record it takes or gives,
  `type Query = { text: string; limit?: i64 }`, and the last parameters of a
  host function, `declare function find(text: string, limit?: i64): i64`. The
  host sees what is left out as nothing, the same nothing as `null`.
- An awaited call does not go through `?.`.

```ts example
type Place = { city: string; zip?: string };
type Person = { name: string; age?: i64; home?: Place; tags: string[] | null };
type Change = { name?: string; age?: i64 };

function find(all: Person[], name: string): Person | null {
  return all.find((p) => p.name === name);
}

function changed(p: Person, change: Change): Person {
  return { ...p, ...change };
}

function label(p: Person | null, short?: boolean): string {
  if (p == null || short) {
    return p?.name ?? "nobody";
  }
  const { name, age = 0, home } = p;
  return `${name} ${age} ${home?.zip ?? "no zip"} ${p.tags?.[0]?.toUpperCase() ?? "-"}`;
}

export function run(n: i64): string {
  const all: Person[] = [
    { name: "Ann", age: n, home: { city: "Oslo", zip: "0150" }, tags: ["new"] },
    { name: "Bo", tags: null },
  ];
  const bo = changed(all[1]!, n > 1 ? { age: n } : {});
  bo.age ??= 30;
  const ann = find(all, "Ann");
  if (ann?.home?.city === "Oslo") {
    ann.home.zip = "0151";
  }
  return `${label(ann)}, ${label(bo)}, ${label(find(all, "Cy"), true)}`;
}
```

### `missing-is-not-null`

A value that is missing is `undefined` to TypeScript, not `null`. Test it with
`!= null` or `== null`, which find both, and write `?? null` where a
`T | null` is wanted.

```ts reject missing-is-not-null
type Task = { title: string; due?: string };

export function late(n: i64): boolean {
  const t: Task = n > 0 ? { title: "a", due: "mon" } : { title: "b" };
  return t.due !== null;
}
```

```ts fix missing-is-not-null
type Task = { title: string; due?: string };

export function late(n: i64): boolean {
  const t: Task = n > 0 ? { title: "a", due: "mon" } : { title: "b" };
  return t.due != null;
}
```

### `one-missing-value`

A field or parameter that may be left out and may also be `null` would have two
kinds of nothing. Choose one: `due?: string`, or `due: string | null`.

```ts reject one-missing-value
type Task = { title: string; due?: string | null };

export function due(n: i64): string {
  const t: Task = { title: `${n}` };
  return t.due ?? "never";
}
```

```ts fix one-missing-value
type Task = { title: string; due?: string };

export function due(n: i64): string {
  const t: Task = { title: `${n}` };
  return t.due ?? "never";
}
```

## String unions

- `type Size = "small" | "medium" | "large"` is a type whose values are
  those strings and no others. A field or parameter may write the union in
  place: `state: "todo" | "done"`. A string literal beside another kind of
  value, `"auto" | number`, is one kind of a union, see
  [Unions of kinds](#unions-of-kinds); for object types see
  [Object types](#object-types).
- A string literal where a union is wanted must be one of its members, and
  the compiler names the nearest member when it is not.
- `const next = "done"` with no type is a `string`, and it is a union member
  too wherever a union holding `"done"` is wanted, as in TypeScript. A
  module constant works the same way. A `let` is a `string` only.
- A union value is a string wherever a string goes: `const s: string = size`,
  a template, `===` against a string, `.length` and the other string
  methods. A `string` is not a union value: compare it with each literal and
  use the literal.
- A union fits another union that has all its members: a value of
  `"left" | "right"` goes where `"left" | "right" | "up"` is wanted.
- A union written in place with the same members as a named union is that
  type, wherever the name is declared. Two names for the same members are two
  names for one type, and errors and the interface use the first.
- Where a union value meets a string, the result is a `string`: in `+`, in
  `<` and the other orderings, and in `c ? a : b` or `a ?? b` whose other
  side is a `string` or a literal that is not a member.
- `const xs: Size[] | null = ["small"]` reads the literals as the element
  type of the array, as it does without `| null`. An array of union values
  is joined after making each one a string:
  ``xs.map((x) => `${x}`).join(", ")``, see [`join-strings`](#join-strings).
- `switch` on a union value has a case for every member, or a `default`
  after the last case, and no case twice. In an `async` function the value switched on is a
  variable.
- `Size | null` is read with `??` and narrowed with `!== null`, like any
  `T | null`, and can be a field or an array element.
- Inside the program a union value is a number that stands for its text, so
  `===` and `switch` do not read text. To the host a union is a WIT `enum`,
  see [Values that cross to the host](#values-that-cross-to-the-host).

```ts example
type Size = "small" | "medium" | "large";
type Task = { title: string; size: Size; state: "todo" | "doing" | "done" };

function points(s: Size): i64 {
  switch (s) {
    case "small":
      return 1;
    case "medium":
      return 3;
    case "large":
      return 8;
  }
}

export function left(n: i64): string {
  const ts: Task[] = [
    { title: "a", size: "small", state: "done" },
    { title: "b", size: n > 0 ? "large" : "medium", state: "todo" },
  ];
  let p = 0;
  let last: Size = "small";
  for (const t of ts) {
    if (t.state !== "done") {
      p = p + points(t.size);
      last = t.size;
    }
  }
  return `${p} ${last.toUpperCase()}`;
}
```

### `known-literal`

A literal that is not a member is a typo, and a `string` is not a member
until it is compared with one. The same goes for a value that a test or the
code that made it has narrowed to some literals.

```ts reject known-literal
type Size = "small" | "large";

export function f(n: i64): i64 {
  const s: Size = n > 0 ? "large" : "smal";
  return s === "large" ? 1 : 0;
}
```

```ts fix known-literal
type Size = "small" | "large";

export function f(n: i64): i64 {
  const s: Size = n > 0 ? "large" : "small";
  return s === "large" ? 1 : 0;
}
```

### `whole-boolean-across`

`true` or `false` alone as a type does not cross to the host, which could
give the other one: write `boolean`. As the field that tells a union's
members apart it crosses.

```ts reject whole-boolean-across
export function weight(big: true): i64 {
  return big ? 5 : 1;
}
```

```ts fix whole-boolean-across
export function weight(big: boolean): i64 {
  return big ? 5 : 1;
}
```

## Number unions

- `type Priority = 1 | 2 | 3` is a type whose values are those numbers and no
  others. A member may be negative or a fraction, `-1 | 0 | 1` or
  `0.5 | 1 | 1.5`. When all members are whole the values are `i64`, and
  otherwise `f64`.
- A value of one is a number wherever a number goes: in `+` and the other
  operators, a comparison, a template and a `Map` key. What `p + 1` gives is
  a plain number again.
- `Record<Priority, string>` has a value for every member, when all are whole,
  see [Records](#records).
- A plain number is not a member until it is compared with each one:
  `if (n === 1 || n === 2 || n === 3) p = n;`. So `p++` and `p += 1` are
  refused, see [`known-literal`](#known-literal).
- `switch` on such a value has a case for every member, or a `default`.
- `parseJson` reads one, and a number that is no member is an error with its
  line and path.
- A value of one crosses to the host as a plain number, and the module's
  interface lists the numbers it may be. A number that the host gives is
  checked as it comes in, and one that is no member does not go in.

```ts example
type Priority = 1 | 2 | 3;
type Task = { title: string; priority: Priority };

function label(p: Priority): string {
  switch (p) {
    case 1:
      return "high";
    case 2:
      return "middle";
    case 3:
      return "low";
  }
}

function priority(n: i64): Priority {
  return n === 1 || n === 2 ? n : 3;
}

export function shown(n: i64): string {
  const tasks: Task[] = [
    { title: "a", priority: priority(n) },
    { title: "b", priority: 2 },
  ];
  tasks.sort((a, b) => a.priority - b.priority);
  return tasks.map((t) => `${t.title} ${label(t.priority)}`).join(", ");
}
```

## Text types

- ``type YearMonth = `${number}-${number}` `` is a type whose values are the
  texts with that form, `"2024-01"` among them. A part between `${` and `}`
  is `string`, `number`, `i64`, `boolean`, another text type, or a union of
  texts or of numbers: `` `${"top" | "left"}-${i64}` ``. A type without such a
  part, `` `abc` ``, is that one text.
- `${number}` stands for a number as a program writes it, `12`, `-0.5` or
  `1e+21`, and also `NaN` and `Infinity`; `01` is one too, and ` 1` and `0x1`
  are not. `${i64}` stands for digits, with a `-` before them or not, and
  `${string}` for any text, `""` too.
- A text written in the program is checked when it compiles, and so is a
  template: `` `${year}-${month}` `` is a `YearMonth` when `year` and `month`
  are numbers. Where the place asks for a `string` or for nothing, a template
  is a `string`, as in TypeScript.
- A text that is known only when the program runs becomes one with `as`:
  `text as YearMonth` stops the program at that line when the text has another
  form, see [`as` and `satisfies`](#as-and-satisfies). A function with the
  result `text is YearMonth` can test first, see
  [Type guards](#type-guards).
- A value of one is a string wherever a string goes, in `+`, `===`, `.slice`,
  as a key of a `Map` or an element of a `Set`. What `month + "!"` gives is a
  `string` again.
- One goes with texts and with other types in a union, `` "auto" |
  `${number}px` ``. After `if (width !== "auto")` it is `` `${number}px` ``.
  Two text types are not told apart by a test, since they are both strings.
- `parseJson` reads one, and a text of another form is an error with its line
  and path. The host gets the form with the type, and a text that the host
  gives is checked before it goes in, see
  [Values that cross to the host](#values-that-cross-to-the-host).

```ts example
type YearMonth = `${number}-${number}`;
type Width = "auto" | `${number}px`;
type Entry = { month: YearMonth; width: Width };

function monthOf(year: i64, month: i64): YearMonth {
  return `${year}-${month}`;
}

function shown(width: Width): string {
  if (width === "auto") return "as wide as it needs";
  const written: `${number}px` = width;
  return written.replace("px", " pixels");
}

export function entries(n: i64): string {
  const all: Entry[] = [
    { month: "2024-01", width: "auto" },
    { month: monthOf(2024, n), width: `${n}px` },
  ];
  const padded = `2025-${String(n).padStart(2, "0")}` as YearMonth;
  const lines = all.map((e) => `${e.month}: ${shown(e.width)}`);
  return [...lines, padded].join(", ");
}
```

### `text-types`

A part of a text type is one that has a single way to be written. `null` is
not written in a text, and the numbers in one are `number` or `i64`, whatever
their size in the program. The type parameter of a generic function may be any
text, so write `string` in its place. A text type stands for at most 1,000
forms, since each union inside it multiplies them; write `string` for one of its
parts when it would have more.

```ts reject text-types
type Tag = `v${i64 | null}`;

export function tag(n: i64): i64 {
  const t: Tag = `v${n}`;
  return t.length;
}
```

```ts fix text-types
type Tag = `v${i64}` | "none";

export function tag(n: i64): i64 {
  const t: Tag = n > 0 ? `v${n}` : "none";
  return t.length;
}
```

## Unions of kinds

- `string | number` is a type whose values are strings and numbers. The kinds
  are: strings or some strings, one number type, booleans, decimals, one list
  type, one function type, object types and one class of the host, and any of
  them may stand beside `null`.
- `typeof v === "string"` says which kind a value is, and after the test `v`
  is that kind in one branch and the others in the other. `typeof` gives
  `"string"`, `"number"` for every number type, `"boolean"`, `"function"` and
  `"object"` for the rest and for `null`, and `"undefined"` for what is
  missing. A `switch (typeof v)` has a case for each kind that `v` may be.
- In a generic, `typeof next === "function"` tells a function from a `T` that
  extends an object type, and from a `Partial<T>` of any `T`:
  `typeof next === "function" ? next(state) : next`.
- `Array.isArray(v)` tells a list from the rest, and `v instanceof Box` what
  `new Box(...)` made, a `Map`, a `Set`, a date or an object of the host.
- `===` works between a union and one of its kinds: `size === "auto"`, after
  which `size` is only a number where the test was false.
- A template and `join` write a union as text when each kind can be written,
  `${id}`, and it is a key of a `Map` or a value of a `Set` when each kind can
  be one. The key `1` and the key `"1"` are two keys.
- Everything else asks for one kind: `+`, a method, a field, an index and a
  condition work after a test, see [`typeof-first`](#typeof-first).
- `c ? "a" : 1`, `n ?? "none"`, `["a", 1]` and a function with a `return` of
  each make a union, as in TypeScript. `||` and `&&` do not, see
  [`one-type-both-sides`](#one-type-both-sides).
- `parseJson` reads a union by what the text holds, when JSON writes each kind
  in its own way: a `string` and a date are both a text there, so that union
  has no form in JSON.
- A union of kinds crosses to the host, which gets the kind and its value, see
  [Values that cross to the host](#values-that-cross-to-the-host).

```ts example
type Size = "auto" | number;
type Child = string | number | Part[] | null;
type Part = { name: string; size?: Size };

function width(size: Size): string {
  return size === "auto" ? "auto" : `${size.toFixed(1)}px`;
}

function shown(c: Child): string {
  if (c === null) return "-";
  if (Array.isArray(c)) {
    return c.map((x) => `${x.name} ${width(x.size ?? "auto")}`).join(", ");
  }
  switch (typeof c) {
    case "string":
      return c.toUpperCase();
    case "number":
      return c.toFixed(2);
  }
}

export function page(n: i64): string {
  const all: Child[] = ["title", n, [{ name: "a", size: n }, { name: "b" }], null];
  return all.map(shown).join("; ");
}
```

### `typeof-first`

A value that may be of several kinds has no `+`, method, field or index until
the program has said which kind it is.

```ts reject typeof-first
export function next(n: i64): string {
  const id: string | i64 = n > 9 ? "last" : n;
  return `${id + 1}`;
}
```

```ts fix typeof-first
export function next(n: i64): string {
  const id: string | i64 = n > 9 ? "last" : n;
  if (typeof id === "string") {
    return id;
  }
  return `${id + 1}`;
}
```

### `parts-told-apart`

A program tells the kinds of a union apart by `typeof`, `Array.isArray` and
`instanceof`. Two lists, two functions, two number types or two classes of the
host look the same to those tests, so a union has one of each: a list whose
elements are a union, `(A | B)[]`, one number type, or an object type for each,
see [`tag-in-unions`](#tag-in-unions).

```ts reject parts-told-apart
function count(rows: string[] | i64[]): i64 {
  return rows.length;
}

export function run(): i64 {
  return count(["a"]);
}
```

```ts fix parts-told-apart
function count(rows: readonly (string | i64)[]): i64 {
  return rows.length;
}

export function run(): i64 {
  return count(["a"]);
}
```

## Type guards

- A function whose result is `x is Row`, for a parameter `x`, returns a
  boolean, and its caller knows by the answer what it gave: `x` is a `Row`
  after `if (isRow(x))`, and one of the other types where the answer was no. A
  method, a local function and an arrow function can be one too.
- TypeScript trusts such a function. tsw checks it: where the function
  returns `true` for a value that is no `Row`, the program stops at that
  `return`. A function that says no to a value that is a `Row` after all, as
  one that also asks for a name does, stops nothing by itself. The program then
  stops where it uses that value as one of the other types.
- The guard is called by its name for its caller to learn from it. A function
  type, a method of an object type and a host function give a `boolean`.

```ts example
type Row = { name: string; size: i64 };
type Size = "small" | "large";

function isSize(text: string): text is Size {
  return text === "small" || text === "large";
}

function isNamed(row: Row | null): row is Row {
  return row !== null && row.name !== "";
}

export function run(text: string): string {
  const size: Size = isSize(text) ? text : "small";
  const all = [{ name: text, size: 1 }, null, { name: "b", size: 2 }];
  const rows: Row[] = all.filter(isNamed);
  return `${size} ${rows.map((r) => r.name).join()}`;
}
```

### `type-guards`

A type guard says of one of its own parameters that it is a part of the type
written for it. It does not change that parameter, and it answers: `asserts x`
and `this is T` are left out.

```ts reject type-guards
function check(x: string | null): asserts x is string {
  assert(x !== null);
}

export function size(n: i64): i64 {
  const text = n > 0 ? "text" : null;
  check(text);
  return text.length;
}
```

```ts fix type-guards
function isText(x: string | null): x is string {
  return x !== null;
}

export function size(n: i64): i64 {
  const text = n > 0 ? "text" : null;
  return isText(text) ? text.length : 0;
}
```

## `as` and `satisfies`

- `x as T` gives `x` the type `T`. A type that takes every `x` is only another
  name for it, `[] as string[]` or `n as number`. A narrower one is checked
  when the program runs, and a value that is not a `T` stops the program there,
  as `x!` does for `null`: `cell as string` for a `string | i64`, `text as
  Size` for a union of strings, `` text as `${number}px` ``, `n as 1 | 2 | 3`,
  `shape as Dot` for one member of a union, `named as Box` for a class and `e as NotFound` for an
  error.
- What is checked is the value itself, by its kind, its tag or its class, and
  not what is inside it, see [`as-checks-one-value`](#as-checks-one-value). `as`
  does not convert either: a text does not become a number, and a `number`
  becomes an `i64` with `toI64`. Nor does it make a readonly value one that can
  change.
- A program that may meet another value tests first, since a stop cannot be
  caught: `typeof`, `===`, `switch` and `instanceof` tell what it is.
- `value satisfies T` checks that `value` fits `T` and keeps the type of the
  value: `{ red: "#f00" } satisfies Record<string, string>` has the field
  `red`, and no other. It stands around `as const` too, `[1, 2] as const
  satisfies readonly number[]`, and in a module constant.

```ts example
type Size = "small" | "large";
type Cell = string | i64 | null;

const PIXELS = { small: 8, large: 24 } satisfies Record<Size, i64>;

export function run(n: i64): i64 {
  const row: Cell[] = ["large", n];
  const size = row[0] as Size;
  const count = row[1] as i64;
  return (size === "large" ? PIXELS.large : PIXELS.small) * count;
}
```

### `as-checks-one-value`

`as` looks at one value when the program runs. What a list or an object holds,
and what a function takes, it would have to take on trust, so a list of strings
is not said to be a list of sizes: each of them is. The other way there is
nothing to check: `(ROLES as readonly string[]).includes(text)` reads a constant
list of literals as strings. `Object.fromEntries(..) as Record<Role, i64>` looks
that every named key is there, and stops the program when one is not.

```ts reject as-checks-one-value
type Size = "small" | "large";

export function run(n: i64): i64 {
  const read = ["small", "large"].slice(0, 1).map((x) => x.trim());
  const sizes = read as Size[];
  return sizes.length + n;
}
```

```ts fix as-checks-one-value
type Size = "small" | "large";

export function run(n: i64): i64 {
  const read = ["small", "large"].slice(0, 1).map((x) => x.trim());
  const sizes = read.map((x) => x as Size);
  return sizes.length + n;
}
```

### `no-type-assertions`

`<T>x`, the older way to write `x as T`, is left out: it is easily read as the
type arguments of a call.

```ts reject no-type-assertions
export function run(n: i64): i64 {
  const xs: (string | i64)[] = [n];
  return <i64>xs[0]!;
}
```

```ts fix no-type-assertions
export function run(n: i64): i64 {
  const xs: (string | i64)[] = [n];
  return (xs[0]! as i64);
}
```

## Unknown values

- `unknown` is a value that the program has yet to look at. It holds texts,
  numbers, booleans, decimals, `null`, dates, errors, objects of a class
  without type parameters, and lists and records whose values are `unknown`.
- A literal is put into one as it stands: `const x: unknown = { id: 7, tags:
  ["a"] }` holds a record with a list in it. A whole number becomes a `number`,
  and stops the program past 2^53, as everywhere.
- A test says what it holds: `typeof x === "string"`, `Array.isArray(x)`, which
  gives a `readonly unknown[]`, `x instanceof Day`, `x === null` and
  `x === "auto"`. A type guard may take one, `(x: unknown): x is Size`.
- `x as T` checks while the program runs and stops it when `x` is no `T`. `T`
  is a type that a test can tell: `number`, `string`, a string union, a class,
  `readonly unknown[]` or `Readonly<Record<string, unknown>>`. An object made by
  a literal or from JSON is read with the last one.
- A list whose elements a test can tell has a type of its own too:
  `readonly string[]`, `readonly Size[]`, `readonly (string | null)[]`,
  `readonly (readonly number[])[]`. A guard says it,
  `(x: unknown): x is readonly string[]`, or `x as readonly string[]`, and both
  look at every element. A whole number in an `unknown` is a `number`, so there
  is no `readonly i64[]`.
- The name that was tested goes on reading the list that is in the `unknown`,
  with every change made to it since. `const tags = x;`, a field, an argument, a
  result, a loop and a method get a list of their own as it is at that moment, so
  `===` between one and another list is refused, see
  [`new-is-never-the-same`](#new-is-never-the-same).
- What comes out of one is read, not changed: the same list or record may be
  held under another type somewhere else.
- `String(x)` and `${x}` write it as JavaScript does: `null`, `1,2` for a list,
  `[object Object]` for a record or an object without a `toString`, and
  `Name: message` for an error. A list that holds itself runs out of stack.
- `parseJson<unknown>(text)` reads JSON of any shape, its numbers as `number`,
  and `JSON.stringify(x)` writes it, a record's fields in the order of
  `Object.keys`. An object of a class throws a `TypeError` there, since it has
  no form in JSON.
- Two `unknown` values are not compared with each other, and one has no `+`,
  field, method, index or condition before a test, see
  [`typeof-first`](#typeof-first).
- An `unknown` does not cross to the host, see
  [`no-unknown-across`](#no-unknown-across).

```ts example
function shown(x: unknown): string {
  if (x === null) return "nothing";
  if (Array.isArray(x)) return x.map(shown).join(", ");
  switch (typeof x) {
    case "string":
      return `"${x}"`;
    case "number":
      return x.toFixed(1);
    case "boolean":
      return x ? "yes" : "no";
    default:
      return Object.entries(x as Readonly<Record<string, unknown>>)
        .map(([key, value]) => `${key}: ${shown(value)}`)
        .join("; ");
  }
}

export function outline(text: string): string {
  const read = parseJson<unknown>(text);
  return read.ok ? shown(read.value) : read.error;
}

function isTexts(x: unknown): x is readonly string[] {
  return Array.isArray(x) && x.every((part) => typeof part === "string");
}

export function tags(text: string): string {
  const read = parseJson<unknown>(text);
  if (!read.ok || !isTexts(read.value)) return "no tags";
  const own = [...read.value, "new"];
  return own.toSorted().join(" ");
}
```

### `unknown-holds-data`

An `unknown` takes a value that a test finds again while the program runs. A
typed object such as a `Row`, a typed list, a `Map` and a function look the same
as any other of their kind, so nothing could give them their type back: keep
them in a place of their own type, or put a literal with the fields to keep
there. For the same reason `x as Row` is refused, and a field is read only after
the program has said what the object is. A list and another kind together,
`string | readonly string[]`, are asked for one by one.

```ts reject unknown-holds-data
type Row = { name: string; count: i64 };

function log(what: string, detail: unknown): string {
  return `${what} ${JSON.stringify(detail)}`;
}

export function run(row: Row): string {
  return log("saved", row);
}
```

```ts fix unknown-holds-data
type Row = { name: string; count: i64 };

function log(what: string, detail: unknown): string {
  return `${what} ${JSON.stringify(detail)}`;
}

export function run(row: Row): string {
  return log("saved", { name: row.name, count: row.count });
}
```

## Types made from other types

- `keyof T` is the union of the names of the fields of `T`, or the keys of a
  `Record`.
- `T["name"]` is the type of a field, `T["a" | "b"]` of either one, `T[number]`
  what a list holds and `T[0]` a place of a tuple.
- `typeof x` is the type of a constant or a variable, and `typeof x.y` of a
  field of it. With `as const` that keeps the values, so
  `(typeof THEMES)[number]` is the union of the texts in the list `THEMES`.
- `Partial<T>` is `T` with every field one that may be left out, and
  `Required<T>` with none. `Pick<T, "a" | "b">` keeps the named fields and
  `Omit<T, "a">` the others. Each is an object type like one written out, and
  they go inside each other: `Partial<Omit<T, "id">>`.
- `Exclude<U, V>` takes members out of a union and `Extract<U, V>` keeps
  them, for unions of texts, numbers, object types and kinds:
  `Extract<Shape, { kind: "circle" }>`. `NonNullable<T>` is `T` without `null`.
- `Partial`, `Required`, `Pick` and `Omit` are for object types, not for a
  class or a union, see [`known-type-form`](#known-type-form). `Omit` takes
  only names that are fields, so a typo in one is an error.
- A type that makes a new one out of each key, `{ [K in keyof T]: ... }`, and
  one that chooses, `A extends B ? X : Y`, are not part of the language, see
  [`no-mapped-types`](#no-mapped-types) and
  [`no-conditional-types`](#no-conditional-types).

```ts example
const THEMES = ["light", "dark"] as const;
type Theme = (typeof THEMES)[number];

type Mail = { id: i64; subject: string; read: boolean; theme: Theme };
type Draft = Omit<Mail, "id" | "read">;
type Errors = Partial<Record<keyof Draft, string>>;

function checked(d: Draft): Errors {
  const errors: Errors = {};
  if (d.subject === "") {
    errors.subject = "Write a subject";
  }
  return errors;
}

function changed(m: Mail, by: Partial<Mail>): Mail {
  return { ...m, ...by };
}

export function run(n: i64): string {
  const draft: Draft = { subject: n > 0 ? "Hi" : "", theme: "dark" };
  const mail = changed({ ...draft, id: n, read: false }, { read: true });
  const subject: Mail["subject"] = checked(draft).subject ?? mail.subject;
  return `${mail.id} ${subject} ${mail.read} ${mail.theme}`;
}
```

### `keys-of-a-type`

`keyof`, `T["name"]`, `Pick` and `Omit` name fields that the type has. A
name that is no field is a typo.

```ts reject keys-of-a-type
type Mail = { id: i64; subject: string };
type Head = Pick<Mail, "id" | "subjct">;

export function f(n: i64): i64 {
  const h: Head = { id: n };
  return h.id;
}
```

```ts fix keys-of-a-type
type Mail = { id: i64; subject: string };
type Head = Pick<Mail, "id" | "subject">;

export function f(n: i64): i64 {
  const h: Head = { id: n, subject: "" };
  return h.id;
}
```

## Module constants

A `const` outside functions names a value that every function can use,
including async functions, local functions and functions the host keeps:

```ts example
type Range = { lo: i64; hi: i64 };

const LIMIT: i64 = 10;
const RATE: number = 2;
const LABEL = `max ${LIMIT}`;
const RANGE: Range = { lo: -LIMIT, hi: LIMIT * 2 };
const STEPS: i64[] = [1, 2, LIMIT];

export function clamp(n: i64): i64 {
  if (n < RANGE.lo) {
    return RANGE.lo;
  }
  return n > RANGE.hi ? RANGE.hi : n + (STEPS[2] ?? 0);
}

export function label(x: f64): string {
  return `${LABEL}: ${x * RATE}`;
}
```

- Its value may be anything that a function of the program could give, a call,
  a `new` or a loop inside a function included: `const PRIMES = sieve(1000)`,
  `const BY_ID = new Map(ROWS.map((r) => [r.id, r] as const))`. The compiler
  works it out while the program compiles, and the module holds the finished
  value, so loading the module and reading the constant cost nothing more. See
  [Constants from calls](#constants-from-calls).
- `const area = (w: i64, h: i64) => w * h;` declares a function, the same as
  `function area(w: i64, h: i64) { return w * h; }`, and `export const` gives
  it to the host.
- It takes the type written on it. With no type, a number is `i64` and a
  number with a point is `f64`, as for a local `const`, and it becomes a
  `number` in the same way.
- A constant uses only what is declared above it, and functions written with
  `function`, as in JavaScript, where a constant read before its line stops
  the module.
- A test of a constant holds after it as for a local one,
  `if (TITLE === null) return 0;`, and for the fields of a constant too. It
  holds in the arrow functions made there, but not in a `function` made there,
  as `tsc` reads it.
- An object or array constant is readonly all the way down: `STEPS` above is
  a `readonly i64[]` and `RANGE` a `Readonly<Range>`. See
  [Readonly values](#readonly-values) for what that allows.
- An object or array constant is one object for the whole life of the module,
  and a use of it builds nothing.

### Constants from calls

A constant may be the result of a call. The compiler runs the call itself, once,
in the order of the text, and writes what it gives into the module:

```ts example
type Unit = { id: string; size: number };

function units(): Unit[] {
  const out: Unit[] = [];
  for (const [i, id] of ["mm", "cm", "dm", "m"].entries()) {
    out.push({ id, size: 10 ** i });
  }
  return out;
}

const UNITS = units();
const SIZE = new Map(UNITS.map((u) => [u.id, u.size] as const));
const HALF = Math.round(UNITS.length / 2);

const scaled = (by: number) => (x: number) => x * by;
const DOUBLED = scaled(2);

export function size(id: string): number {
  return DOUBLED(SIZE.get(id) ?? 0) + HALF;
}
```

- The value is the one that the call gives in the running program, on every
  engine, since the compiler runs the same wasm.
- The functions that only constants use are not in the module.
- The call has no host: no clock, no data and no `console`. A call that asks for
  one is an error, `constants-without-host`.
- A call that throws, stops, or needs more than the compiler gives is an error at
  the constant, `constants-that-finish`. The compiler gives all constants of a
  program together 10 million rounds of loops and calls, a billion steps of
  wasm, 256 MiB of memory and calls nested 10,000 deep, and their finished
  values may take 4 MiB. The limits are counted, not timed, so a program
  compiles on every machine or on none.
- The value is readonly all the way down, and may not be one that changes by
  itself, `constants-that-stay`.
- A constant that is a literal, `const LIMIT = 10`, has its value from the
  start, so a function that a constant above it calls may read it already.

### `no-module-variables`

Only a call's return value and its host writes survive the call, so there are
no variables outside functions, only constants.

```ts reject no-module-variables
let total: i64 = 0;

export function add(n: i64): i64 {
  return n;
}
```

```ts fix no-module-variables
export function add(total: i64, n: i64): i64 {
  return total + n;
}
```

### `constants-with-a-value`

A constant names a value, so a call that gives none cannot be one.

```ts reject constants-with-a-value
function check(n: i64): void {
  if (n < 0) {
    throw new Error("below zero");
  }
}

const LIMIT = check(10);

export function cap(n: i64): i64 {
  return n > 10 ? 10 : n;
}
```

```ts fix constants-with-a-value
function checked(n: i64): i64 {
  if (n < 0) {
    throw new Error("below zero");
  }
  return n;
}

const LIMIT = checked(10);

export function cap(n: i64): i64 {
  return n > LIMIT ? LIMIT : n;
}
```

### `constants-above`

A constant uses only what is declared above it: constants, classes and
functions written as `const f = () => ..`. A function written with `function`
may stand anywhere, but what it uses while the constant is worked out must stand
above the constant too.

```ts reject constants-above
const LIMIT = BASE * 2;
const BASE = 10;

export function cap(n: i64): i64 {
  return n > LIMIT ? LIMIT : n;
}
```

```ts fix constants-above
const BASE = 10;
const LIMIT = BASE * 2;

export function cap(n: i64): i64 {
  return n > LIMIT ? LIMIT : n;
}
```

### `constants-without-host`

A constant is worked out while the program compiles, and the host is not there
yet. Ask the host inside a function.

```ts reject constants-without-host
declare function getNum(id: i64): i64;

const START = getNum(1);

export function since(t: i64): i64 {
  return t - START;
}
```

```ts fix constants-without-host
declare function getNum(id: i64): i64;

export function since(t: i64): i64 {
  return t - getNum(1);
}
```

### `constants-that-finish`

A call that a constant makes must come to its end: it may not throw, stop, or
take longer or more memory than the compiler gives it. The error names the line
where the call ended.

```ts reject constants-that-finish
function share(of: i64, parts: i64): i64 {
  if (parts === 0) {
    throw new Error("no parts");
  }
  return idiv(of, parts);
}

const EACH = share(12, 0);

export function each(n: i64): i64 {
  return EACH * n;
}
```

```ts fix constants-that-finish
function share(of: i64, parts: i64): i64 {
  if (parts === 0) {
    throw new Error("no parts");
  }
  return idiv(of, parts);
}

const EACH = share(12, 4);

export function each(n: i64): i64 {
  return EACH * n;
}
```

### `constants-that-stay`

A constant never changes, so it holds nothing that changes by itself: no
function that changes a variable which it keeps, or hands out a list that it
keeps and that may be changed, no generator and no walk over a map. Such a value
is made inside a function. A function that only reads what it keeps is a
constant like any other.

```ts reject constants-that-stay
function counter(): () => i64 {
  let n = 0;
  return () => {
    n += 1;
    return n;
  };
}

const NEXT = counter();

export function first(): i64 {
  return NEXT();
}
```

```ts fix constants-that-stay
function counter(): () => i64 {
  let n = 0;
  return () => {
    n += 1;
    return n;
  };
}

export function first(): i64 {
  const next = counter();
  return next();
}
```

### `constants-do-not-change`

An object or array constant does not change. Copy it into a local and change
the copy.

```ts reject constants-do-not-change
type Range = { lo: i64; hi: i64 };

const RANGE: Range = { lo: 0, hi: 10 };

export function widen(n: i64): i64 {
  RANGE.hi = RANGE.hi + n;
  return RANGE.hi;
}
```

```ts fix constants-do-not-change
type Range = { lo: i64; hi: i64 };

const RANGE: Range = { lo: 0, hi: 10 };

export function widen(n: i64): i64 {
  const range = { ...RANGE };
  range.hi = range.hi + n;
  return range.hi;
}
```

## Defaults and destructuring

- A parameter may have a default, `rate: f64 = 0.5`. A call may leave out
  the last arguments that have one, and the compiler fills them in where the
  function is called, so a default is built from literals and module
  constants. A parameter with a default and no type takes the type of the
  default: `count = 1` is an `i64`. Methods, constructors, `async` functions
  and functions inside functions take defaults too. A function used as a value
  is called with every argument, but where any number of values is asked,
  `(...xs: i64[]) => i64`, see [`rest-parameters`](#rest-parameters). A default goes where its parameter
  goes, so a readonly constant is a default only for a readonly parameter:
  copy it for a parameter the function changes, `xs: i64[] = [...BASE]`.
- A parameter written `max?: i64` may be left out without a default, and is
  then missing, see [Missing values](#missing-values).
- The last parameter can take any number of values, `...tags: string[]`, and a
  call can spread a list into it, `label("a", ...tags)`, see
  [`rest-parameters`](#rest-parameters).
- `const { x, y } = p` and `const { x: left } = p` read fields of a record,
  a class or a union narrowed to one member into their own variables, as
  `const x = p.x` would. `const { x, ...rest } = p` copies the fields that are
  not named into a new object. `const { limit = 10 } = options` gives a field
  that is left out a value. `let { x } = p` gives copies the code may
  change. `const { x, y } = await load();` waits as `const p = await load();`
  does.
- `const [a, b] = xs` reads elements from the start of an array. An array can
  be shorter than the pattern, so each is `T | null`, as `xs[0]` is.
  `const [a = 0] = xs` gives a missing element a value, `const [, b] = xs`
  skips one, and `const [first, ...rest] = xs` copies the rest into a new
  array. On a list written in place, `const [a, b] = [n, "x"]`, each name
  takes its own value and type, and so do the names of a
  [tuple](#tuples), `const [key, count] = pair`.
- `const [a, b] = x` takes the first values of anything that a loop goes over:
  a text gives its characters, a map its entries, and a set, an iterator, a
  generator and the matches of a pattern what they hold. It asks for as many
  as it names and no more, and a generator ends there, as in JavaScript.
- Patterns nest, `const { from: { x }, tags: [tag] } = line`, and also stand
  in a parameter, `function area({ w, h }: Size)`, in an arrow,
  `ps.map(({ x }) => x)`, and in a loop, `for (const { x, y } of ps)`.
- An assignment takes a pattern of what can be assigned:
  `[a, b] = [b, a];`, `[xs[i], xs[j]] = [xs[j]!, xs[i]!];`,
  `({ x, y } = p);`. The right side is read first, so a swap works.

```ts example
const RATE: f64 = 0.1;

type Order = { total: f64; items: i64 };

function fee(total: f64, rate: f64 = RATE): f64 {
  return total * rate;
}

export function charge(total: f64, items: i64): f64 {
  const order: Order = { total, items };
  const { total: sum, items: count } = order;
  return fee(sum) + fee(toF64(count), 1.0);
}

function dearest([first, ...rest]: Order[]): f64 {
  let best = first ? first.total : 0;
  for (const { total } of rest) {
    best = Math.max(best, total);
  }
  return best;
}

export function top(a: f64, b: f64): f64 {
  return dearest([{ total: a, items: 1 }, { total: b, items: 2 }]);
}
```

### `default-from-literals`

A default is filled in where the function is called, so it is built from
literals and module constants. Compute anything else inside the function, or in
a module constant.

```ts reject default-from-literals
function scaled(x: i64, by: i64 = x * 2): i64 {
  return x * by;
}

export function run(n: i64): i64 {
  return scaled(n);
}
```

```ts fix default-from-literals
function scaled(x: i64, by: i64 | null = null): i64 {
  return x * (by ?? x * 2);
}

export function run(n: i64): i64 {
  return scaled(n);
}
```

### `destructure-names`

A pattern names fields of an object, or the first values of a list or of
anything else that a loop goes over.
A field takes a default when it may be left out, `limit?: i64`. A field that
is always there takes none, and one that may be `null` is read with `??`,
because a default does not stand in for `null`.

```ts reject destructure-names
type P = { x: i64; y: i64 };

export function sum(n: i64): i64 {
  const p: P = { x: n, y: 1 };
  const { x, y = 2 } = p;
  return x + y;
}
```

```ts fix destructure-names
type P = { x: i64; y: i64 };

export function sum(n: i64): i64 {
  const p: P = { x: n, y: 1 };
  const { x, y } = p;
  return x + y;
}
```

## Files

A program can be split into files. The host compiles the main file, and the
compiler reads every file it imports, and every file those import, into one
program:

```ts example
// file: main.ts
import { type Row, LIMIT, label } from "./rows.ts";
import { clamp } from "./util/num.ts";

export function show(n: i64): string {
  const r: Row = { id: clamp(n, LIMIT), name: "a" };
  return label(r);
}
// file: rows.ts
import { clamp } from "./util/num.ts";

export type Row = { id: i64; name: string };

export const LIMIT: i64 = 10;

export function label(r: Row): string {
  return `${r.name}${clamp(r.id, LIMIT)}`;
}
// file: util/num.ts
export function clamp(n: i64, hi: i64): i64 {
  return n > hi ? hi : n;
}
```

- Imports stand at the top of a file and take two forms: `import { a, b } from
  "./file.ts"` for some names, and `import * as m from "./file.ts"` for all of
  them, used as `m.a`. The path starts with `./` or `../`, ends with `.ts` and
  stays inside the program's folder. `import { type Row }` and `import type
  { Row }` are the same import, for a type only.
- `export` goes on a function, class, type, interface or constant. A file
  sees only its own names and the names it imports.
- A file can export again what another one exports: `export { a, type Row }
  from "./file.ts"` for some names, `export * from "./file.ts"` for all. The
  file itself does not see those names unless it imports them too.
- Only the main file's exported functions are called by the host, a constant
  that holds a function and a function exported again included. The host does
  not see its exported classes and other constants. An exported function of
  another file is for the files that import it, so it may be generic.
- A name belongs to its file. Two files may each have their own `scale`,
  exported or not. A file that needs two things of one name imports one of
  them under another, `import { area as circleArea } from "./circle.ts"`, and
  `export { area as circleArea } from "./circle.ts"` gives it on so. When an
  error speaks of a name that its file does not see, it says where the name
  is from, `Row (in a.ts)`. Only what the host sees by name is one for the
  whole program, see [`one-host-name`](#one-host-name).
- Files have no variables outside functions either, see
  [`no-module-variables`](#no-module-variables), and nothing runs when a file
  is imported: its constants are values and its functions wait to be called.
  Constants are built in import order, as in JavaScript.

### `named-imports`

A file is imported for its names, or as one name for all of them, and has no
default export.

```ts reject named-imports
// file: main.ts
import double from "./math.ts";

export function f(n: i64): i64 {
  return double(n);
}
// file: math.ts
export function double(n: i64): i64 {
  return n * 2;
}
```

```ts fix named-imports
// file: main.ts
import { double as twice } from "./math.ts";

export function f(n: i64): i64 {
  return twice(n);
}
// file: math.ts
export function double(n: i64): i64 {
  return n * 2;
}
```

`import { default as f }`, `import "./file.ts"` and `import()` are rejected
the same way, and so is a name that is a string or a word of the language,
`export { f as if }`.

### `file-is-no-value`

The `m` of `import * as m` stands for a file. A program names what it uses
from it, `m.f`, and does not pass `m` along or look a name up in it by text,
so it is always clear which function runs.

```ts reject file-is-no-value
// file: main.ts
import * as math from "./math.ts";

export function f(n: i64): i64 {
  const { double } = math;
  return double(n);
}
// file: math.ts
export function double(n: i64): i64 {
  return n * 2;
}
```

```ts fix file-is-no-value
// file: main.ts
import * as math from "./math.ts";

export function f(n: i64): i64 {
  const double = math.double;
  return double(n);
}
// file: math.ts
export function double(n: i64): i64 {
  return n * 2;
}
```

### `import-from-files`

An import names a file of the program by its whole name.

```ts reject import-from-files
// file: main.ts
import { double } from "./math";

export function f(n: i64): i64 {
  return double(n);
}
// file: math.ts
export function double(n: i64): i64 {
  return n * 2;
}
```

```ts fix import-from-files
// file: main.ts
import { double } from "./math.ts";

export function f(n: i64): i64 {
  return double(n);
}
// file: math.ts
export function double(n: i64): i64 {
  return n * 2;
}
```

### `export-on-declarations`

`export` is written on the declaration. Export lists, `export default` and
`export * as m from "./a.ts"` are rejected, and so is `export type` for a name
from another file that is a value as well.

```ts reject export-on-declarations
// file: main.ts
import { double } from "./math.ts";

export function f(n: i64): i64 {
  return double(n);
}
// file: math.ts
function double(n: i64): i64 {
  return n * 2;
}

export { double };
```

```ts fix export-on-declarations
// file: main.ts
import { double } from "./math.ts";

export function f(n: i64): i64 {
  return double(n);
}
// file: math.ts
export function double(n: i64): i64 {
  return n * 2;
}
```

### `known-export`

A file imports only what the other file exports.

```ts reject known-export
// file: main.ts
import { double } from "./math.ts";

export function f(n: i64): i64 {
  return double(n);
}
// file: math.ts
function double(n: i64): i64 {
  return n * 2;
}
```

```ts fix known-export
// file: main.ts
import { double } from "./math.ts";

export function f(n: i64): i64 {
  return double(n);
}
// file: math.ts
export function double(n: i64): i64 {
  return n * 2;
}
```

### `import-what-you-use`

A file imports every name it uses from another file.

```ts reject import-what-you-use
// file: main.ts
import { double } from "./math.ts";

export function f(n: i64): i64 {
  return double(n) + half(n);
}
// file: math.ts
export function double(n: i64): i64 {
  return n * 2;
}

export function half(n: i64): i64 {
  return n - n % 2;
}
```

```ts fix import-what-you-use
// file: main.ts
import { double, half } from "./math.ts";

export function f(n: i64): i64 {
  return double(n) + half(n);
}
// file: math.ts
export function double(n: i64): i64 {
  return n * 2;
}

export function half(n: i64): i64 {
  return n - n % 2;
}
```

### `no-import-cycles`

Imports do not go in a circle. Move what two files share into a third file
that both import.

```ts reject no-import-cycles
// file: main.ts
import { a } from "./a.ts";

export function f(n: i64): i64 {
  return a(n);
}
// file: a.ts
import { b } from "./b.ts";

export const BASE: i64 = 1;

export function a(n: i64): i64 {
  return b(n) + 1;
}
// file: b.ts
import { BASE } from "./a.ts";

export function b(n: i64): i64 {
  return n + BASE;
}
```

```ts fix no-import-cycles
// file: main.ts
import { a } from "./a.ts";

export function f(n: i64): i64 {
  return a(n);
}
// file: a.ts
import { b } from "./b.ts";

export function a(n: i64): i64 {
  return b(n) + 1;
}
// file: b.ts
import { BASE } from "./base.ts";

export function b(n: i64): i64 {
  return n + BASE;
}
// file: base.ts
export const BASE: i64 = 1;
```

### `one-export-per-name`

A file gives one thing by a name. When two `export *` bring different things
of one name, the file says which one it gives.

```ts reject one-export-per-name
// file: main.ts
import { area } from "./shapes.ts";

export function f(n: i64): i64 {
  return area(n);
}
// file: shapes.ts
export * from "./square.ts";
export * from "./circle.ts";
// file: square.ts
export function area(n: i64): i64 {
  return n * n;
}
// file: circle.ts
export function area(n: i64): i64 {
  return n * n * 3;
}
```

```ts fix one-export-per-name
// file: main.ts
import { area, circleArea } from "./shapes.ts";

export function f(n: i64): i64 {
  return area(n) + circleArea(n);
}
// file: shapes.ts
export * from "./square.ts";
export { area } from "./square.ts";
export * from "./circle.ts";
export { area as circleArea } from "./circle.ts";
// file: square.ts
export function area(n: i64): i64 {
  return n * n;
}
// file: circle.ts
export function area(n: i64): i64 {
  return n * n * 3;
}
```

### `one-host-name`

The host knows a type, a class and a function by its name alone. Two different
types that reach the host have different names, even in two files, and a host
class is declared in one file, which the others import it from. A host function
may be declared in every file that calls it, each time with the same types.

```ts reject one-host-name
// file: main.ts
import { type Row as Sale, total } from "./sales.ts";

type Row = { id: i64; name: string };

export function label(r: Row): string {
  return `${r.id} ${r.name}`;
}

export function sum(all: Sale[]): i64 {
  return total(all);
}
// file: sales.ts
export type Row = { price: i64; count: i64 };

export function total(all: readonly Row[]): i64 {
  return all.reduce((sum, r) => sum + r.price * r.count, 0);
}
```

```ts fix one-host-name
// file: main.ts
import { type Sale, total } from "./sales.ts";

type Row = { id: i64; name: string };

export function label(r: Row): string {
  return `${r.id} ${r.name}`;
}

export function sum(all: Sale[]): i64 {
  return total(all);
}
// file: sales.ts
export type Sale = { price: i64; count: i64 };

export function total(all: readonly Sale[]): i64 {
  return all.reduce((sum, r) => sum + r.price * r.count, 0);
}
```

## Readonly values

A readonly value does not change. The objects and arrays of a module constant
are readonly, and a type can say that a place only reads what it holds:

```ts example
type Point = { x: i64; y: i64 };
type Shape = { name: string; points: Point[] };

const SQUARE: Shape = {
  name: "square",
  points: [{ x: 0, y: 0 }, { x: 1, y: 0 }, { x: 1, y: 1 }, { x: 0, y: 1 }],
};
const STEPS: i64[] = [1, 2, 3];

function width(s: Readonly<Shape>): i64 {
  return s.points.map(p => p.x).reduce((a, b) => (a > b ? a : b), 0);
}

function total(xs: readonly i64[]): i64 {
  return xs.reduce((a, b) => a + b, 0);
}

export function run(n: i64): i64 {
  const moved = [...SQUARE.points];
  moved.push({ x: n, y: n });
  const mine: Shape = { name: "mine", points: [{ x: n, y: 0 }] };
  return width(SQUARE) + width(mine) + total(STEPS) + moved.length;
}
```

- `Array<T>` is another way to write `T[]`.
- `readonly T[]`, or `ReadonlyArray<T>`, is an array that is only read. Its
  elements are `T`.
- `Readonly<T>` is `T` with everything in it readonly: its fields, and the
  objects and arrays they hold, all the way down. TypeScript's `Readonly<T>`
  stops at the fields; tsw's only rejects more, so the program is still valid
  TypeScript.
- `readonly x: T` on a field of an object type: the field is set when the
  object is made, and not written after.
- A readonly value is read as usual: fields, `a[i]`, `.length`, `map`,
  `filter`, `forEach`, `some`, `every`, `find`, `findIndex`, `reduce` and
  `toSorted`. `map`, `filter` and `toSorted` make new arrays, which are not
  readonly; their elements are what the function returns, or the same
  readonly elements.
- A field write, an index write, `push` or `sort` on a readonly value is
  rejected.
- A readonly value goes only to a place whose type is readonly. Every way a
  value moves goes to a place: a variable that is declared or assigned, a
  field or an array element that is assigned, an argument of any call
  (functions, methods, `new`, host functions and resource methods), `return`,
  an element or a field of an array or object literal, and a use inside a
  local function, an array method's function or a function the host keeps,
  which has the type of the variable it uses. A `const` or `let` with no type
  takes the type of its value, so `const xs = STEPS` is `readonly i64[]`.
- A value that can change goes to a readonly place as it is, with no copy:
  the readonly name only reads it. An object or array literal made for a
  readonly place takes readonly values in it too: with
  `function show(m: Readonly<Menu>)`, `show({ title: "File", items: ITEMS })`
  needs no copy of the constant `ITEMS`.
- A function value goes to a function type that reads more and changes less: a
  `() => Row` to a `() => Readonly<Row>`, and a `(r: Readonly<Row>) => void`
  to a `(r: Row) => void`.
- As in TypeScript, a type written `readonly T[]` goes only to a type written
  so, also inside a readonly object, whose fields keep the types they are
  written with ([`readonly-written`](#readonly-written)).
- A function that only reads a parameter takes a readonly value there though
  its type does not say `readonly`: `light(WHITE)` works for
  `function light(c: Color)` ([below](#functions-that-only-read)).
- Unlike TypeScript, a readonly value does not go to any other place that is
  not readonly: `Readonly<Point>` does not go to `Point`, and `readonly i64[]`
  does not go to `i64[]`. An array whose elements can change does not go to
  an array of readonly elements that can itself change, `Point[]` to
  `Readonly<Point>[]`, because a readonly point put in through the second
  name could be changed through the first; it goes to
  `readonly Readonly<Point>[]`.
- To change it, copy it: `[...xs]` for an array and `{ ...o }` for an object,
  with more elements or fields if you like, `[...xs, 4]` and
  `{ ...o, x: 1 }`. A copy is shallow: the copy can change, and the values in
  it are the same readonly values. `[...GRID]` of a constant
  `GRID: i64[][]` is `(readonly i64[])[]`; to change the rows too, copy each
  one, `GRID.map(r => [...r])`.
- A value is copied only where the program copies it, so the program does
  what it does in JavaScript.

When the fix is a copy, the error says which, and `CompileError.fix` holds it
for a tool to apply: the text that replaces a span of the program, such as
`[...STEPS]` in place of `STEPS`.

### Functions that only read

A parameter written `Color` takes a readonly value when the function only
reads it. The compiler looks at the whole body, and at the functions that the
body passes the value on to:

```ts example
type Color = { r: i64; g: i64; b: i64 };

const WHITE: Color = { r: 255, g: 255, b: 255 };
const BLACK: Color = { r: 0, g: 0, b: 0 };
const ALL: Color[] = [WHITE, BLACK];

function light(c: Color): i64 {
  return c.r + c.g + c.b;
}

function lighter(a: Color, b: Color): Color {
  return light(a) > light(b) ? a : b;
}

function total(colors: Color[]): i64 {
  return colors.map(light).reduce((a, b) => a + b, 0);
}

export function run(n: i64): i64 {
  const mine: Color = { r: n, g: n, b: n };
  mine.r = 1;
  return lighter(mine, WHITE).g + total(ALL) + ALL.map(light).length;
}
```

- This holds for functions, methods, constructors, functions inside others, and
  a function given by its name or written in place, as in `ALL.map(light)` and
  `ALL.map((c: Color) => c.r)`.
- The function may collect what it reads in a variable, a list or a map of its
  own, and give that back:

```ts example
type Row = { id: i64; team: string };

const ROWS: Row[] = [
  { id: 1, team: "a" },
  { id: 2, team: "b" },
  { id: 3, team: "a" },
];

function byTeam(rows: Row[]): Map<string, Row[]> {
  const out = new Map<string, Row[]>();
  for (const r of rows) {
    const same = out.get(r.team) ?? [];
    same.push(r);
    out.set(r.team, same);
  }
  return out;
}

export function run(n: i64): i64 {
  const teams = byTeam(ROWS);
  teams.set("c", [{ id: n, team: "c" }]);
  return teams.size + (teams.get("a")?.length ?? 0);
}
```

- What a call gives back of a constant stays readonly: `lighter(mine, WHITE)`
  above is a `Readonly<Color>`, and `teams` a map that changes while its rows
  do not. A call with values that can change gives a `Color`.
- A function that changes the value, or puts it where it could be changed
  later, in a field, or in a list or a map that came from somewhere else, does
  not take it. The error stands at the call and names the line in the function
  ([`readonly-parameter`](#readonly-parameter)).
- A `Readonly<Color>` also keeps a constraint that asks for a `Color`:
  `function first<T extends Color>(xs: readonly T[])` takes `ALL`.
- The body has to be known at the call. A function value in a parameter or a
  field, a method called through an `interface`, `super(..)` and a function of
  the host take a readonly value only where their type says
  `Readonly<Color>`. Functions inside others that pass the value on to each
  other are followed 16 deep.
- A parameter written `T[]` does not take a value written `readonly T[]`,
  since TypeScript refuses that ([`readonly-written`](#readonly-written)). A
  constant `ALL: Color[]` is not written so.

### `readonly-no-change`

`push`, a field write and an index write do not work on a readonly value, and
neither does a method that changes its object. A method that only reads it does,
`SHAPE.area()`. A local that holds a constant is readonly too: copy the constant
where the local is made.

```ts reject readonly-no-change
const SIZES: i64[] = [1, 2, 4];

export function sizes(n: i64): i64 {
  const xs = SIZES;
  xs.push(n);
  return xs.length;
}
```

```ts fix readonly-no-change
const SIZES: i64[] = [1, 2, 4];

export function sizes(n: i64): i64 {
  const xs = [...SIZES];
  xs.push(n);
  return xs.length;
}
```

#### `readonly-capture`

A local function uses a variable with its type, so a readonly value it uses
does not change there either.

```ts reject readonly-capture
const BASE: i64[] = [1, 2];

export function collect(n: i64): i64 {
  const xs = BASE;
  const add = (x: i64): void => {
    xs.push(x);
  };
  add(n);
  return xs.length;
}
```

```ts fix readonly-capture
const BASE: i64[] = [1, 2];

export function collect(n: i64): i64 {
  const xs = [...BASE];
  const add = (x: i64): void => {
    xs.push(x);
  };
  add(n);
  return xs.length;
}
```

### `readonly-value`

A readonly value cannot go where it could be changed: a parameter of a
function that does more than read it, a variable, a field, a return value, an
array or object literal. Copy it, or declare that place readonly. The examples below show each place.

#### `readonly-parameter`

A function that changes its argument, or keeps it where it could be changed,
does not take a constant: pass a copy. One that only reads it does
([Functions that only read](#functions-that-only-read)), and the error names
the line that does more.

```ts reject readonly-parameter
const STEPS: i64[] = [1, 2, 3];

function total(xs: i64[]): i64 {
  xs.push(10);
  return xs.reduce((a, b) => a + b, 0);
}

export function run(n: i64): i64 {
  return total(STEPS) + n;
}
```

```ts fix readonly-parameter
const STEPS: i64[] = [1, 2, 3];

function total(xs: i64[]): i64 {
  xs.push(10);
  return xs.reduce((a, b) => a + b, 0);
}

export function run(n: i64): i64 {
  return total([...STEPS]) + n;
}
```

#### `readonly-variable`

A variable whose type can change does not hold a readonly value.

```ts reject readonly-variable
const START: i64[] = [1, 2];

export function grow(n: i64): i64 {
  const xs: i64[] = START;
  xs.push(n);
  return xs.length;
}
```

```ts fix readonly-variable
const START: i64[] = [1, 2];

export function grow(n: i64): i64 {
  const xs: i64[] = [...START];
  xs.push(n);
  return xs.length;
}
```

#### `readonly-field`

A field whose type can change does not hold a readonly value.

```ts reject readonly-field
type Cart = { items: i64[] };

const DEFAULTS: i64[] = [1, 2];

export function reset(n: i64): i64 {
  const c: Cart = { items: [n] };
  c.items = DEFAULTS;
  c.items.push(n);
  return c.items.length;
}
```

```ts fix readonly-field
type Cart = { items: i64[] };

const DEFAULTS: i64[] = [1, 2];

export function reset(n: i64): i64 {
  const c: Cart = { items: [n] };
  c.items = [...DEFAULTS];
  c.items.push(n);
  return c.items.length;
}
```

#### `readonly-return`

A function whose return type can change does not return a readonly value.

```ts reject readonly-return
const ZEROS: i64[] = [0, 0, 0];

function zeros(): i64[] {
  return ZEROS;
}

export function count(n: i64): i64 {
  const z = zeros();
  z.push(n);
  return z.length;
}
```

```ts fix readonly-return
const ZEROS: i64[] = [0, 0, 0];

function zeros(): i64[] {
  return [...ZEROS];
}

export function count(n: i64): i64 {
  const z = zeros();
  z.push(n);
  return z.length;
}
```

#### `readonly-in-literal`

An object or array literal is a new value that can change, so a field or an
element whose type can change does not take a readonly value, unless the
literal is made for a readonly place.

```ts reject readonly-in-literal
type Menu = { title: string; items: string[] };

const ITEMS: string[] = ["open", "save"];

export function size(n: i64): i64 {
  const m: Menu = { title: "File", items: ITEMS };
  m.items.push(`recent ${n}`);
  return m.items.length;
}
```

```ts fix readonly-in-literal
type Menu = { title: string; items: string[] };

const ITEMS: string[] = ["open", "save"];

export function size(n: i64): i64 {
  const m: Menu = { title: "File", items: [...ITEMS] };
  m.items.push(`recent ${n}`);
  return m.items.length;
}
```

#### `readonly-written`

A constant or a value that a kept function uses is readonly though its type
does not say so, and it goes to every place that only reads it. A type that
says `readonly T[]` itself goes only to a type that says it too, because
TypeScript refuses it anywhere else. Write `readonly` in the field's type, or
copy the array.

```ts reject readonly-written
type Menu = { title: string; items: string[] };

function size(m: Readonly<Menu>): i64 {
  return m.title.length + m.items.length;
}

export function run(items: string[]): i64 {
  const seen: readonly string[] = items;
  return size({ title: "File", items: seen });
}
```

```ts fix readonly-written
type Menu = { title: string; items: readonly string[] };

function size(m: Readonly<Menu>): i64 {
  return m.title.length + m.items.length;
}

export function run(items: string[]): i64 {
  const seen: readonly string[] = items;
  return size({ title: "File", items: seen });
}
```

#### `readonly-object`

`Readonly<Point>` does not go to `Point`, though TypeScript allows it: the
function that takes a `Point` may change it.

```ts reject readonly-object
type Point = { x: i64; y: i64 };

function nudge(p: Point, n: i64): i64 {
  p.x = p.x + n;
  return p.x;
}

function shifted(p: Readonly<Point>, n: i64): i64 {
  return nudge(p, n);
}

export function run(n: i64): i64 {
  return shifted({ x: 1, y: 2 }, n);
}
```

```ts fix readonly-object
type Point = { x: i64; y: i64 };

function nudge(p: Point, n: i64): i64 {
  p.x = p.x + n;
  return p.x;
}

function shifted(p: Readonly<Point>, n: i64): i64 {
  return nudge({ ...p }, n);
}

export function run(n: i64): i64 {
  return shifted({ x: 1, y: 2 }, n);
}
```

### `copy-is-shallow`

A copy changes only its own level: the arrays and objects in it stay
readonly. Copy each level that changes.

```ts reject copy-is-shallow
const GRID: i64[][] = [[1, 2], [3]];

export function cells(n: i64): i64 {
  const rows: i64[][] = [...GRID];
  const first = rows[0] ?? [];
  first.push(n);
  return first.length + rows.length;
}
```

```ts fix copy-is-shallow
const GRID: i64[][] = [[1, 2], [3]];

export function cells(n: i64): i64 {
  const rows: i64[][] = GRID.map(r => [...r]);
  const first = rows[0] ?? [];
  first.push(n);
  return first.length + rows.length;
}
```

### `readonly-field-set-once`

A `readonly` field of an object type is set when the object is made. Make a
new object with the new value.

```ts reject readonly-field-set-once
type Tag = { readonly id: i64; label: string };

export function relabel(n: i64): i64 {
  const t: Tag = { id: 1, label: "a" };
  t.id = n;
  return t.id;
}
```

```ts fix readonly-field-set-once
type Tag = { readonly id: i64; label: string };

export function relabel(n: i64): i64 {
  const t: Tag = { id: 1, label: "a" };
  const u: Tag = { ...t, id: n };
  return u.id;
}
```

## Function values

A function type, `(a: T, b: U) => R` or `(a: T) => Promise<R>`, is a type
like any other. A variable, a field of an object type or a class, an array
element, `T | null`, a parameter, a result and a type argument can have one.
A function value is an arrow, a local function, a top-level function's name or
a declared host function's name, and it is called as `f(x)` or `o.f(x)`.

```ts
type Check = (t: Task) => boolean;

class Rule {
  name: string;
  check: Check;
  constructor(name: string, check: Check) {
    this.name = name;
    this.check = check;
  }
}

function late(t: Task): boolean {
  return t.due < 10;
}

const rules: Rule[] = [new Rule("late", late), new Rule("big", (t) => t.hours > 8)];
const failed = rules.filter((r) => r.check(task)).map((r) => r.name);
```

- Two function types are the same when their parameter types, their result
  and `async` match. Parameter names do not count, as in TypeScript. Types
  that differ only in what is readonly fit when the function reads no more
  than it gets and gives no less than is asked: a `() => Row` goes where a
  `() => Readonly<Row>` is wanted, and not the other way.
- A value of type `F | null` is checked first, as any nullable value is:
  `if (f !== null) { f(x); }`. Indexing an array of functions gives
  `F | null` too.
- An `async` function value is awaited like an `async` function:
  `const v = await job(n);`.
- A local function named with `const` can have a function type on its name,
  which gives its parameters and result their types:
  `const late: Check = (t) => t.due < 10;`. A `let` that holds a function has
  a function type.
- A function inside a function is written as `const f = (x: i64) => ...` or as
  `function f(x: i64) { ... }`. The second form can be called above its line,
  once the variables that it uses are declared. Both may use what is declared
  below them, and then run after it. Both may call themselves and each other,
  and then write their result's type.
- A function value goes where more arguments are given than it takes, as in
  TypeScript: `(x: i64) => boolean` is taken for
  `(x: i64, place: i64) => boolean`, and so it may take a wider value than it
  is given or give a narrower one.
- A function value of a generic function is made with an arrow that calls it,
  `(x) => first(x)`. A host function that takes a function is made into a value
  the same way. `===` tells whether two function values are the same one.
- A function value crosses to the host like any other value, both ways:
  as a parameter or result of a host function, a resource method or an
  export, and inside a record, a list or `T | null` (see
  [Functions and the host](#functions-and-the-host)).

A function **stays in its call** when it is only called there, passed straight
to an array method, or passed to a parameter of a program function that lets
it stay. Then it reads and changes the variables around it:

```ts
function each(xs: i64[], f: (x: i64) => void): void {
  for (const x of xs) {
    f(x);
  }
}

let total: i64 = 0;
each(xs, (x) => {
  total += x;
});
```

A function **leaves its call** when it is stored anywhere but a local `const`,
returned, put in a field or an array, or passed to a parameter that lets it
leave. It keeps the variables it uses, `this` among them, and may change them,
as in TypeScript. Each call of the function around it makes new ones, and so
does each round of a loop, for a variable of the `for` too:

```ts
function counter(): () => i64 {
  let n = 0;
  return () => {
    n += 1;
    return n;
  };
}

const next = counter();
next();
next();
```

Such a function stays **inside the program**: it lives as long as the call of
the host that made it, its awaits included. A function that the **host gets**
copies what it uses instead, since the host may run it when that call is long
over. It does not use a variable that changes later
([`capture-const`](#capture-const)), `this`
([`no-capture-this`](#no-capture-this)) or a local function that uses one
([`local-function-stays`](#local-function-stays)), and what it uses is readonly
all the way down (see [`no-change-captured`](#no-change-captured) and
[`kept-reads-only`](#kept-reads-only)).

The compiler refuses a function that breaks these rules where it sees that the
host gets it: written in the call of a host function, given by its name, or
passed to a parameter that goes to the host. When a function comes another way,
out of a variable, a field or another function, the program finds out while it
runs. It then stops at the line that gives the function to the host, or, when
an export or a callback returns it to the host, at the function itself. So it
does when the function is only used by the one that the host gets:

```ts
const next = counter();
later(() => next() + 1);
```

A function that leaves its call and uses nothing that changes goes to the host
like any other. To give the host what one of the others works out, call it
first:

```ts
const n = next();
later(() => n + 1);
```

The compiler sees the whole program, so it works out each parameter from the
body of its function: a parameter lets a function leave when the body stores
it, returns it or passes it on in a way that leaves, and the host gets it when
the body gives it to the host. For `x.each(f)` it looks
at the method of the class when it knows the class, from `this` or from the
type or the `new` that the variable was declared with. Otherwise it looks at
every method with that name, of a class or written in an object, and `f` stays
when it stays in all of them; it leaves when a field of an object type or a
method of the host has that name too, since the function there may be any. An
error names the line where the host gets the function.

Functions passed to array methods work as before:

```ts
const open = tasks.filter(t => !t.done);
const hours = open.map(t => t.hours).reduce((sum, h) => sum + h, 0);
const late = (t: Task): boolean => t.due < today;
if (late(open[0] ?? first)) { ... }
```

- Array methods take a function: `map`, `filter`, `forEach`, `some`, `every`,
  `find` (gives `T | null`), `findIndex` (gives `-1` when nothing matches) and
  `reduce`. The function gets the element and its index as `i64`; `reduce`'s
  gets the running value first. The element's type comes from the array, so
  `t => ...` needs no type.
- A function that takes a `number` goes where whole numbers are given, as in
  TypeScript, and gets each one as a `number`: `rows.map((row, i: number) =>
  i / 2)` and `counts.map(halved)` with a `halved(x: number)`. The other way
  round is refused, since a `number` need not be whole: `prices.map(f)` with an
  `f(n: i64)`.
- `filter`, `find` and `findLast` give the type that the test asked for, as in
  TypeScript: `rows.filter((r) => r !== null)` of a `(Row | null)[]` is a
  `Row[]`, and so is `rows.filter(isRow)` with a function that returns
  `r is Row`, see [Type guards](#type-guards). `rows.filter(Boolean)` keeps
  what is true as a condition, and gives a `Row[]` too.
- `xs.map(String)` writes each element as text, as `${x}` does, and
  `xs.map(Boolean)` tells of each one whether it is true as a condition.
- `reduce` and `reduceRight` without a start value start from the first or the
  last element. An empty list has none, and stops the program, where
  JavaScript throws.
- `return` leaves the function, not the loop.
- A top-level function's name or a function value works too: `xs.map(double)`.
- A local value or parameter with the name of a top-level function hides
  it: `load()` where `load` is an `i64` is an error, as in TypeScript, and
  so is `await load()` where `load` is a local function.
- A function reads the variables it names where it is written: an inner
  variable with the same name where it is stored or handed over does not
  change it.
- `sort` and `toSorted` take a function that compares two elements, such as
  `(a, b) => a - b`: a negative number puts `a` first, a positive one puts
  `b` first, and `0` (or `NaN`, as in JavaScript) keeps their order. The sort
  is stable, as in JavaScript: elements that compare as `0` stay in the order
  they had. `sort` changes the array and gives back the same array;
  `toSorted` gives a sorted copy and leaves the array as it was, so it also
  works on a readonly array.
- The compare function only compares. It can be called on other pairs, in
  another order, than in Node, so a function that changes something or calls
  the host does not give Node's result, and neither does one that does not
  order the elements one way (`a` before `b`, `b` before `c` and `c` before
  `a`), which JavaScript leaves to each engine. tsw does not check either.

### `local-function-stays`

A local function that uses a `let` variable around it that changes stays in the
program, so it is not given to the host. Make the value it needs a `const`.

```ts reject local-function-stays
declare function later(f: () => i64): void;

export function steps(n: i64): i64 {
  let count = n;
  const bump = (): i64 => {
    count += 1;
    return count;
  };
  later(bump);
  return count;
}
```

```ts fix local-function-stays
declare function later(f: () => i64): void;

export function steps(n: i64): i64 {
  const start = n;
  const next = (): i64 => start + 1;
  later(next);
  return start;
}
```

### `function-value-type`

A function used as a value needs a known type: put it where a function type is
written, or give its parameters their types.

```ts reject function-value-type
export function pick(n: i64): i64 {
  const fs = [(x) => x * 2];
  return fs.length + n;
}
```

```ts fix function-value-type
export function pick(n: i64): i64 {
  const fs = [(x: i64) => x * 2];
  return fs.length + n;
}
```

### `async-matches-type`

An `async` arrow goes where the function type returns a `Promise`, and an
arrow without `async` where it does not. An arrow that only passes the call of
an async function on, `retry(() => load(1))`, needs no `async`.

```ts reject async-matches-type
declare function loadNum(k: i64): Promise<i64>;

type Load = (k: i64) => Promise<i64>;

export async function run(n: i64): Promise<i64> {
  const load: Load = (k) => k + 1;
  const v = await load(n);
  return v;
}
```

```ts fix async-matches-type
declare function loadNum(k: i64): Promise<i64>;

type Load = (k: i64) => Promise<i64>;

export async function run(n: i64): Promise<i64> {
  const load: Load = async (k) => {
    const v = await loadNum(k);
    return v + 1;
  };
  const v = await load(n);
  return v;
}
```

### `local-function-const`

A local function that does not change is a `const`. A `let` that holds a
function has a function type, `let f: (x: i64) => i64 = ...`.

```ts reject local-function-const
export function twice(n: i64): i64 {
  let f = (x: i64): i64 => x * 2;
  return f(n);
}
```

```ts fix local-function-const
export function twice(n: i64): i64 {
  const f = (x: i64): i64 => x * 2;
  return f(n);
}
```

### `no-recursive-local`

Functions inside a function may call each other in a circle, as `even` and
`odd` do. A generic one may not, so make it and those it calls top-level
functions.

```ts example
export function isEven(n: i64): boolean {
  const even = (k: i64): boolean => (k <= 0 ? k === 0 : odd(k - 1));
  const odd = (k: i64): boolean => (k <= 0 ? false : even(k - 1));
  return n < 100 && even(n);
}
```

```ts reject no-recursive-local
export function turns(n: i64): string[] {
  function left<T>(xs: T[], k: i64): T[] {
    return k <= 0 ? xs : right(xs.slice(1), k - 1);
  }
  function right<T>(xs: T[], k: i64): T[] {
    return k <= 0 ? xs : left(xs.slice(0, -1), k - 1);
  }
  return left(["a", "b", "c", "d"], n);
}
```

```ts fix no-recursive-local
function left<T>(xs: T[], k: i64): T[] {
  return k <= 0 ? xs : right(xs.slice(1), k - 1);
}

function right<T>(xs: T[], k: i64): T[] {
  return k <= 0 ? xs : left(xs.slice(0, -1), k - 1);
}

export function turns(n: i64): string[] {
  return left(["a", "b", "c", "d"], n);
}
```

### `reduce-start`

Without a start value `reduce` starts from the first element, so its function
gives a value of the element's type. For a result of another type, write the
value it starts from.

```ts reject reduce-start
export function letters(word: string): i64 {
  const words = [word, "list"];
  return words.reduce((n, w) => n.length + w.length);
}
```

```ts fix reduce-start
export function letters(word: string): i64 {
  const words = [word, "list"];
  return words.reduce((n, w) => n + w.length, 0);
}
```

### `sort-compares`

`sort()` and `toSorted()` without a function compare as text, so in JavaScript
`[10, 9, 1].sort()` gives `[1, 10, 9]`. They take no function only for a list
of strings, `names.sort()`, which goes by the characters' numbers as in
JavaScript; every other list needs a compare function.

```ts reject sort-compares
export function smallest(n: i64): i64 {
  const xs: i64[] = [n, 10, 9];
  xs.sort();
  return xs[0] ?? 0;
}
```

```ts fix sort-compares
export function smallest(n: i64): i64 {
  const xs: i64[] = [n, 10, 9];
  xs.sort((a, b) => a - b);
  return xs[0] ?? 0;
}
```

### `sort-returns-number`

The compare function gives a number, not `boolean`: JavaScript reads `true`
as `1` and `false` as `0`, which never puts `a` first.

```ts reject sort-returns-number
export function smallest(n: i64): i64 {
  const xs: i64[] = [n, 10, 9];
  xs.sort((a, b) => a > b);
  return xs[0] ?? 0;
}
```

```ts fix sort-returns-number
export function smallest(n: i64): i64 {
  const xs: i64[] = [n, 10, 9];
  xs.sort((a, b) => (a > b ? 1 : a < b ? -1 : 0));
  return xs[0] ?? 0;
}
```

### `sort-readonly`

`sort` changes the array, so it does not take a readonly one. `toSorted`
makes a sorted copy.

```ts reject sort-readonly
const PRICES: i64[] = [30, 10, 20];

export function cheapest(n: i64): i64 {
  PRICES.sort((a, b) => a - b);
  return (PRICES[0] ?? 0) + n;
}
```

```ts fix sort-readonly
const PRICES: i64[] = [30, 10, 20];

export function cheapest(n: i64): i64 {
  const sorted = PRICES.toSorted((a, b) => a - b);
  return (sorted[0] ?? 0) + n;
}
```

### `reverse-readonly`

`reverse` changes the array, so it does not take a readonly one.
`toReversed` makes a reversed copy.

```ts reject reverse-readonly
const STEPS: i64[] = [1, 2, 3];

export function last(n: i64): i64 {
  return (STEPS.reverse()[0] ?? 0) + n;
}
```

```ts fix reverse-readonly
const STEPS: i64[] = [1, 2, 3];

export function last(n: i64): i64 {
  return (STEPS.toReversed()[0] ?? 0) + n;
}
```

### `callback-not-a-value`

An array method takes a function, not other values.

```ts reject callback-not-a-value
export function count(n: i64): i64 {
  const xs: i64[] = [n, n + 1];
  const k = 2;
  return xs.filter(k).length;
}
```

```ts fix callback-not-a-value
export function count(n: i64): i64 {
  const xs: i64[] = [n, n + 1];
  const k = 2;
  return xs.filter(x => x > k).length;
}
```

## Functions and the host

A function value crosses to the host like any other value. A host function or
a method of a host resource can take one, such as one it runs at once or one
it keeps for an event, and it can give one back; an export can take one from
the host and give one to it:

```ts
declare class Order {
  note(text: string): Order;
  onPaid(f: () => void): Order;
}
declare function order(key: i64): Order;

order(k).note("Gift").onPaid(() => ship(item));
```

The host functions in this section's examples, such as `later`, `laterAsync`
and `applyNow`, are the test host's and exist only for the examples. An app
calls only the functions its own host gives (see
[`host-from-world`](#host-from-world)).

- Pass any function value: an arrow, a local function, a top-level function's
  name, a host function's name, or a value held in a variable, a field or an
  array. The parameter types come from the declaration, so `(x) => ...` needs
  no type.
- The host may run the function while the call is still running, as
  `applyNow` does, or keep it and run it later, as `onPaid` does.
- The function keeps a copy of each value it uses from around it, as the value
  is when the function is made. Every later run starts from those copies.
- It uses only variables and parameters from around it that do not change
  after it is made, and local functions that use only those, and not `this`. It
  does not change what it uses:
  inside it, every value it uses is readonly all the way down, so an array
  it uses is a `readonly T[]` there and an object a `Readonly<T>`, and it
  passes them on only to places declared that way. A host's parameters are
  (see [Values that cross to the host](#values-that-cross-to-the-host)).
- The compiler refuses a function that breaks these two rules where it sees it
  go to the host. One that it does not see, because it comes out of a variable,
  a field, a list or a call, stops the program (see
  [Function values](#function-values)), whether it is given alone, inside a
  record or a list, as the result of an export, or used by the function that is
  given. The kind of the stop is "a
  function for the host uses variables that change".
- It can use a resource from around it and call its methods in every run. It
  keeps the resource's handle, so it does not `drop` the resource; the code
  that gave it the resource drops it once no run needs it.
- The function type's parameters and result are values that can cross to the
  host (see [Values that cross to the host](#values-that-cross-to-the-host));
  it can also return `void`.
- A function type that returns `Promise<T>` or `Promise<void>` takes an
  `async` function: an `async` arrow, `async (n) => { ... }`, or the name of
  a top-level `async function`. The host starts it, and it can `await` like
  any other `async` function. A function type that does not return a Promise
  takes a function without `async`, which the host runs to the end without
  waiting (see [`async-matches-type`](#async-matches-type)).
- A function the host gives, as an argument of an export or the result of a
  host function, is a value like the program's own: the program calls it,
  stores it, passes it on and hands it back the same way, and a call of it
  calls the host.
- An `async` function hands functions to the host before or after an
  `await` alike.

For the host: a function value crosses as one `i32` handle, flat and in
memory, where it takes 4 bytes aligned to 4. A handle the program gives is the
address of the function's block in its memory, never 0 and a multiple of 8,
and it is good while the call that gave it runs. A handle the host gives has
`2` in its low two bits; the program calls it through the import
`[call-host]<type>(handle, ...arguments)`. `<type>` is the function type as
tsw writes it, with its parameters named `a`, `b`, ..., such as
`[call-host](a: i64) => i64`, and the program imports one for each function
type that crosses. A handle that is neither stops the program where it comes
in.

To run a function the program gave, call the export
`[call]<type>(handle, ...arguments)`, named the same way; the program exports
one for each function type that crosses. It takes a handle the host gave too,
and then calls the host back. Its parameters past 16 flat values go to memory
as any export's do.

An error that leaves such a function does not stop the program. The export
returns zeros, and the exported `i32` global `__thrown` holds the address of
seven `i32`s: the name's pointer and length, the message's pointer and length,
the error's own address, the site of its `throw` and, with the call stack on,
the depth it was thrown at. Otherwise `__thrown` is 0. A host function that
got such an error returns at once, with any result, and the program goes on
with the error at its call. To handle the error instead, the host calls
`__throw(0)`, which clears it, and `__throw(address)` throws it again while
the same call runs. An error that nothing catches in an export, or in an
`async` function, stops the program, with `__thrown` set the same way.

To refuse a call, a host function writes a name and a message as UTF-8 at
`cabi_realloc(0, 0, 1, length)` each, calls
`__new_error(name, name_length, message, message_length)`, which returns the
error's address, passes that to `__throw`, and returns any result. The
program tests for an error after each call of a host function, before it reads
the result; for an `async` one it tests after the call and after `[result]`.
An import whose result is `never` has no wasm result, and its host always
refuses: when no error is there after the call, the program stops at it as at a
failed assertion.

To keep functions after the call, write their handles as `i32`s at
`cabi_realloc(0, 0, 4, 4 * n)` and call `__hold(ptrs, n)`: it moves the
functions and every value they use to the held area at the bottom of the
heap, raises `__heap_base` past them, clears the call area and returns the
address of `n` `i32`s in the held area: each function's new handle, in the
order given, which stays valid from then on. To run one later, call `__reset`
and pass its new handle to `[call]<type>`; nothing is copied, so a run costs
the same however much the program holds. Hold the functions a later run hands
over the same way. To let go of functions no longer needed, write the handles
still needed as `i32`s at `cabi_realloc(0, 0, 4, 4 * n)` and call
`__compact(ptrs, n)`: it keeps only what those reach, moves it down to
`__held_lo`, writes each handle's new value over it and clears the call area;
`__compact(0, 0)` lets go of everything. `__compact` first needs room past the
heap for a copy of the whole held area, so a held area larger than half of
what the memory may still grow to cannot be compacted.

Every later run of a kept function shares the values it uses, which stay
in the held area, so the run copies nothing; this is why they are readonly
inside it.

A function whose type returns a Promise runs as an `async` export does.
`[call]<type>(handle, ...arguments)` returns an `i32` frame pointer instead of
the result. The frame's first 8 bytes are its state, an `i64`: `-1` when the
run is done, and otherwise the run waits on the host call it made last. To let
it wait, call `__pack(frame)` and keep the live block, as for an `async`
export; when the host call's answer is ready, restore the block, answer and
call `[call]<type>$resume(frame)`. Once the state is `-1`,
`[call]<type>$result(frame)` returns the result, as `<name>$result` does. A
run of a held function copies the values it uses out of the held area when it
starts, so its frame does not point there. The
host calls an `async` function value of its own itself, so `[call]<type>`
stops the program when it is given one: the program calls such a value
through `[call-host]<type>` and `[result][call-host]<type>`, as it calls an
`async` host function.

Two things need more before a waiting call is packed. Functions the call
handed over in this stretch are not reachable from its frame, and a function
the host gave it in this stretch from the held area may sit in its frame,
where a later `__compact` would move it away. In either case the host holds
the frame with the functions: it passes the frame first, `__hold([frame,
...handles], n)`, then calls `__thaw` with the frame's new address, which
copies the frame and what it uses back above `__heap_base` and returns the
frame's pointer there, and packs that. `__thaw` needs room past the heap for
a copy of the whole held area, as `__compact` does, so the host does this
only in those two cases. The host may then call `__compact` while the call
waits.

Every `string` that crosses between the host and the program crosses the same
way, as in the WebAssembly component model's canonical ABI: as two `i32`s, a
pointer and a length in UTF-8 bytes. That holds for an argument of an export,
of a function handed to the host, and of a host function or resource method,
and for a result either way.

- A `string` the host passes in, as an argument of an export or of a function
  handed to it, is a pointer and a length. To make one, call the export
  `cabi_realloc(0, 0, 1, len)`, write the bytes at the pointer it returns, and
  pass the pointer and `len`. `cabi_realloc(p, old, 1, len)` shrinks a string
  made this way in place, or copies it to a larger one; an alignment over 4 or
  a length over 1,610,612,664 bytes (three for each unit of the longest
  string) stops the program. Call `cabi_realloc` after
  `__reset` when running a kept function later, and do not call `__gc`,
  `__pack`, `__hold` or `__compact` between `cabi_realloc` and the call, since
  they move the heap.
- A `string` the program passes to a host function or resource method is a
  pointer and a length into the program's memory, valid until the host
  function returns.
- A host function or resource method that returns a `string` takes one more
  `i32` as its last parameter, a pointer to 8 bytes, and returns nothing: it
  writes the string's pointer and length there, each a 4-byte little-endian
  `u32`. The bytes come from `cabi_realloc(0, 0, 1, len)` or sit in the inbox.
- An export that returns a `string`, including `<name>$result` of an `async`
  export, returns a pointer to 8 bytes holding the string's pointer and length,
  each a 4-byte little-endian `u32`. Read the bytes before the next call into
  the program.

The program checks every string that comes in, when the function starts or
the host function returns: bytes that are not valid UTF-8 (a stray
continuation byte, an overlong form, a surrogate, a value past U+10FFFF or a
cut-off sequence) stop the program, and so does a pointer and length that
`cabi_realloc` did not give out together and that do not lie in the inbox.

The host sets how much memory each app may use, with the engine's own store
limits: `StoreLimitsBuilder::memory_size` in wasmtime and in wasmi. The
module itself allows the full 4 GiB, so an app that needs much memory runs as
long as its host lets it. Every pointer the program hands the host, a held
block, a frame or a blob, is an unsigned 32-bit address, so one past 2 GiB
works as any other. When the program needs more than the limit, it stops
with a trap; a host that has the engine trap when growing fails, as wasmtime's
`trap_on_grow_failure(true)` does, sees that trap instead.

A host can write a string without a call into the program, in the inbox: a
fixed 16 KiB area that a program with strings coming in exports as the `i32`
globals `__inbox` (its start) and `__inbox_len` (16384). Write the bytes
anywhere in the inbox and pass, or write back, their pointer and length;
several strings of one call can share it. The program copies a string from the
inbox into its own memory and checks the UTF-8 as it copies, so the host can
write over the inbox after that; a string that runs past the end of the inbox
stops the program.

A resource handle that the program keeps, in its state or in a function the
host keeps, stays as it is: the host keeps it valid while the instance lives,
unless the program drops it. When `__hold`, `__compact` or `__pack` collects,
it calls the `__keep` import for each handle the program still holds, a
resource's or that of a function the host gave (and with `0` for a resource
variable of a waiting `async` call that is not set yet), and leaves the
handle unchanged in the block. `__hold` reports only the handles of
what it moves, and `__compact` reports every handle still held, so a host that
frees, right after `__compact`, the handles it did not report keeps every
handle a later run uses. The host may refuse a handle that is stale when the
program uses it.

```ts example
declare class Item {
  price(): i64;
  apply(f: (x: i64) => i64): i64;
  onSold(f: (left: i64) => i64): Item;
}
declare function getItem(k: i64): Item;
declare function later(f: () => i64): void;
declare function applyNow(f: (x: i64) => i64): i64;
declare function laterHear(f: (s: string) => string): void;

function bonus(x: i64): i64 {
  return x + 1;
}

export function show(n: i64): i64 {
  const base = n * 10;
  const it = getItem(n);
  later(() => bonus(base));
  later(() => it.price() + base);
  laterHear((s) => `${s} ${base}`);
  getItem(n)
    .onSold((left) => bonus(left + base))
    .onSold(bonus);
  return applyNow((x) => x + base) + getItem(n).apply((x) => x * base);
}
```

### `capture-const`

A function that the host gets sees its copies, never later changes to a
variable, so it only uses variables and parameters that do not change after it
is made. Copy the value into a `const` first.

```ts reject capture-const
declare function later(f: () => i64): void;

export function arm(n: i64): i64 {
  let count = n;
  later(() => count);
  count += 1;
  return count;
}
```

```ts fix capture-const
declare function later(f: () => i64): void;

export function arm(n: i64): i64 {
  let count = n;
  const now = count;
  later(() => now);
  count += 1;
  return count;
}
```

### `no-change-captured`

A function the host gets changes only its copy of what it uses, and the copy
is gone when the run ends. Return the result, or pass it to the host.

```ts reject no-change-captured
declare function later(f: () => i64): void;

export function arm(n: i64): i64 {
  const xs: i64[] = [n];
  later(() => {
    xs.push(1);
    return xs.length;
  });
  return 0;
}
```

```ts fix no-change-captured
declare function later(f: () => i64): void;

export function arm(n: i64): i64 {
  const xs: i64[] = [n];
  later(() => xs.length + 1);
  return 0;
}
```

### `kept-reads-only`

Every later run of a function the host keeps shares the values it uses, so it
reads them as readonly all the way down, also through a function it calls.
Declare that function's parameter readonly, and it takes the value without a
copy.

```ts reject kept-reads-only
type Line = { name: string; qty: i64 };
declare function later(f: () => i64): void;

function grow(lines: Line[]): i64 {
  lines.push({ name: "more", qty: 1 });
  return lines.length;
}

export function arm(n: i64): i64 {
  const lines: Line[] = [{ name: "a", qty: n }];
  later(() => grow(lines));
  return 0;
}
```

```ts fix kept-reads-only
type Line = { name: string; qty: i64 };
declare function later(f: () => i64): void;

function count(lines: readonly Readonly<Line>[]): i64 {
  return lines.length + 1;
}

export function arm(n: i64): i64 {
  const lines: Line[] = [{ name: "a", qty: n }];
  later(() => count(lines));
  return 0;
}
```

### `no-capture-this`

A function that the host gets does not use `this`. Copy the fields it needs
into `const` variables.

```ts reject no-capture-this
declare function later(f: () => i64): void;

class Counter {
  step: i64;
  constructor(step: i64) {
    this.step = step;
  }
  arm(): void {
    later(() => this.step * 3);
  }
}

export function run(n: i64): i64 {
  new Counter(n).arm();
  return n;
}
```

```ts fix no-capture-this
declare function later(f: () => i64): void;

class Counter {
  step: i64;
  constructor(step: i64) {
    this.step = step;
  }
  arm(): void {
    const s = this.step;
    later(() => s * 3);
  }
}

export function run(n: i64): i64 {
  new Counter(n).arm();
  return n;
}
```

### `no-drop-captured`

A function the host keeps uses its resources again in every run, so it does not
`drop` one it got from around it. Drop it from the code that gave it the
resource, once no run needs it.

```ts reject no-drop-captured
declare class Item {
  price(): i64;
}
declare function getItem(k: i64): Item;
declare function later(f: () => i64): void;

export function arm(k: i64): i64 {
  const it = getItem(k);
  later(() => {
    const p = it.price();
    drop(it);
    return p;
  });
  return 0;
}
```

```ts fix no-drop-captured
declare class Item {
  price(): i64;
}
declare function getItem(k: i64): Item;
declare function later(f: () => i64): void;

export function arm(k: i64): i64 {
  const it = getItem(k);
  later(() => it.price());
  return 0;
}
```

### `label-is-used`

A label names a loop or a block, and `break outer;` leaves it from anywhere
inside, as in TypeScript; `continue outer;` goes on with the next round of the
loop it names. A label that no `break` or `continue` names is refused: most
often it is an object literal that was read as a block, as in
`map((x) => { size: x })`, which needs `({ size: x })`.

```ts reject label-is-used
export function find(n: i64): i64 {
  outer: for (let i = 0; i < n; i++) {
    for (let j = 0; j < n; j++) {
      if (i * j === 6) {
        break;
      }
    }
  }
  return 0;
}
```

```ts fix label-is-used
export function find(n: i64): i64 {
  outer: for (let i = 0; i < n; i++) {
    for (let j = 0; j < n; j++) {
      if (i * j === 6) {
        break outer;
      }
    }
  }
  return 0;
}
```

## Console

`console.log`, `info`, `warn`, `error` and `debug` give the host a line of
text: what they are called with, written as text and joined by a space. They
take what a template takes and also `null`, which is written `null`, as is a
value that is missing; an object is refused, see
[`template-scalars`](#template-scalars). Unlike in JavaScript, a `%d` or `%s`
in the first text is only text, and an error is its name and message.

```ts example
export function total(name: string, prices: number[]): number {
  console.log("adding up", name, prices.length);
  const sum = prices.reduce((a, b) => a + b, 0);
  if (sum < 0) console.warn(name, "is below zero:", sum);
  return sum;
}
```

The host shows or keeps the line as it likes. Each one is a host function in
the namespace `console` of the module's interface, `console.log` with one
parameter `text: string` and no result, and a module imports only those it
calls. `console` is part of the language, so a program does not declare it,
and one compiled against a world that lacks a function it calls is refused,
see [`host-from-world`](#host-from-world).

## JSON

`parseJson<T>(text)` reads a JSON text into a value of the type `T`, and checks
all of it. It gives `{ ok: true; value }`, or `{ ok: false; error }` where
`error` says where the text does not fit and why, so a program uses the value
only after it has looked at `ok`. `JSON.stringify(value)` writes a value as
JSON text.

```ts example
type Item = { name: string; count: i64; note?: string };
type Order = { id: i64; to: string | null; items: Item[] };

export function heavyItems(text: string): string {
  const read = parseJson<Order>(text);
  if (!read.ok) return read.error;
  const heavy: Item[] = read.value.items.filter((item) => item.count > 10);
  return JSON.stringify(heavy);
}
```

- For `{"id": 7, "to": null, "items": [{"name": "nut", "count": 2.5}]}` this
  gives `line 1, items[0].count: expected a whole number, not 2.5`.
- `T` may hold strings, booleans, every number type, `decimal`, string unions,
  text types, `| null`, lists, tuples, object types and unions of them that a field tells
  apart, unions of kinds that JSON writes each in its own way, `Record`, `Partial` of one, and the types of `Temporal` as their
  texts. Types may hold themselves. Others are refused, see
  [`json-types`](#json-types).
- `parseJson<unknown>(text)` reads a text of any shape, and so does a field or
  an element that is `unknown`, see [Unknown values](#unknown-values).
- A field that `T` does not have is passed over, and one that is missing is an
  error unless it is written with `?`. `null` fits only `| null`, not a field
  that may be left out. Where a union is told apart by the fields that its
  members have, a text with the fields of two members, or of none, is an error.
  A field that tells the types of a union apart may stand anywhere in the object.
- A whole number is read exactly, up to the largest `u64`, and `14.0` and
  `1.4e1` are whole numbers too. A `number` is the nearest one to the text, but
  a whole number with more digits than a `number` keeps is an error, since an
  id must not change on its way in: read it into an `i64`. A `decimal` keeps
  its digits, so `12.50` stays `12.50`.
- Two fields of one name, half of a surrogate pair, comments, a comma after the
  last item and lists or objects more than 128 deep are errors.
- `JSON.stringify(value, null, 2)` puts each field on a line of its own, two
  spaces further in at each level. The indent may be a text, and JavaScript's
  limit of 10 characters holds.
- Fields are written in the order of the type, not of the literal that made the
  value, and a field that is missing is left out. A `number` that is `NaN` or
  infinite is written `null`, as JavaScript does, and `parseJson` does not read
  that back into a `number`. A value more than 128 deep, or one that holds
  itself, throws an error that the program can catch.
- What `JSON.stringify` writes, `parseJson` reads back as the same value.

### `json-needs-type`

`JSON.parse` gives a value that nothing has checked, and `as Settings` after it
only claims a type: a missing field is found much later, somewhere else.
`parseJson` checks the text against the type and gives the reason when it does
not fit.

```ts reject json-needs-type
type Settings = { dark: boolean; size: i64 };

export function size(text: string): i64 {
  const settings = JSON.parse(text);
  return settings.size;
}
```

```ts fix json-needs-type
type Settings = { dark: boolean; size: i64 };

export function size(text: string): i64 {
  const settings = parseJson<Settings>(text);
  return settings.ok ? settings.value.size : 12;
}
```

### `json-types`

JSON has texts, numbers, booleans, `null`, lists and objects. In JavaScript
`JSON.stringify` writes a `Map` or a `Set` as `{}` and drops a function without
a word, so what was written does not read back. Here a type without a JSON form
is refused: put a list or a `Record` in its place, or make an object with the
fields to write.

```ts reject json-types
export function saved(names: string[]): string {
  const seen = new Set(names);
  return JSON.stringify(seen);
}
```

```ts fix json-types
export function saved(names: string[]): string {
  const seen = new Set(names);
  const once: string[] = [...seen];
  return JSON.stringify(once);
}
```

## Bytes

Bytes are a list of small numbers, `u8[]`, kept one byte each. A host passes a
file as one, and every method of a list works on it. Four functions go between
bytes, text and base64:

- `toUtf8(text)` gives the bytes of a text, and `parseUtf8(bytes)` the text in
  them, or `null` when they are not UTF-8.
- `toBase64(bytes)` writes bytes as base64, and `parseBase64(text)` gives the
  bytes, or `null` when the text is not base64.

```ts example
export function readable(file: u8[]): string {
  return parseUtf8(file) ?? `${file.length} bytes that are not text`;
}

export function link(file: u8[]): string {
  return toBase64(file, { alphabet: "base64url", omitPadding: true });
}

export function opened(sent: string): u8[] {
  return parseBase64(sent) ?? [];
}
```

- `parseUtf8` leaves out a byte order mark (EF BB BF) at the start, which some
  programs put before a text, and keeps one anywhere else. `TextDecoder` does
  the same, but where it puts `\u{fffd}` for bytes it cannot read, `parseUtf8`
  gives `null`.
- `toBase64` takes `alphabet: "base64url"`, which writes `-` and `_` for `+`
  and `/`, so the text can stand in a web address, and `omitPadding: true`,
  which leaves out the `=` at the end.
- `parseBase64` reads both alphabets, with or without the `=`, and passes over
  spaces and line breaks. A text that mixes the two alphabets, has too many or
  too few `=`, or ends in bits that belong to no byte is not base64: two
  different texts without spaces give the same bytes only by their alphabet or
  their `=`.

### `bytes-are-lists`

JavaScript has many types for bytes: `Uint8Array`, `ArrayBuffer`, `Buffer`,
`Blob`. Here a list of `u8` is the only one, and `i16[]`, `f32[]` and the others
are kept as tightly as JavaScript's typed arrays. `btoa` fails on most
languages' letters and `atob` gives text that is no text, so `toBase64` and
`parseBase64` work on bytes.

```ts reject bytes-are-lists
export function code(name: string, password: string): string {
  return btoa(`${name}:${password}`);
}
```

```ts fix bytes-are-lists
export function code(name: string, password: string): string {
  return toBase64(toUtf8(`${name}:${password}`));
}
```

## Dates

Dates and times are `Temporal`, the date library of JavaScript that replaces
`Date`. A date never changes, and each type says what it knows:

| type | what it is | as text |
| --- | --- | --- |
| `Temporal.PlainDate` | a day of the calendar | `2026-03-08` |
| `Temporal.PlainTime` | a time on the clock | `09:30:00` |
| `Temporal.PlainDateTime` | both, with no time zone | `2026-03-08T09:30:00` |
| `Temporal.Instant` | a moment, the same everywhere | `2026-03-08T00:30:00Z` |
| `Temporal.ZonedDateTime` | a moment and the time zone it is seen in | `2026-03-08T09:30:00+09:00[Asia/Seoul]` |
| `Temporal.Duration` | a length of time | `P1DT2H` |

```ts example
export function due(start: string, days: i64): string {
  let day = Temporal.PlainDate.from(start).add({ days });
  if (day.dayOfWeek > 5) day = day.add({ days: 8 - day.dayOfWeek });
  return day.toString();
}

export function late(due: string, today: string): i64 {
  const by = Temporal.PlainDate.from(due).until(Temporal.PlainDate.from(today));
  return by.sign > 0 ? by.days : 0;
}
```

- `from` reads a date from its text, from an object with its fields or from
  another date, and a program catches the error when the text is not a date.
  A method that takes a date takes those too: `day.until("2026-12-31")`.
- `${day}` writes a date as its text, and `toString` takes options.
- `a.equals(b)` tells whether two dates are the same and
  `Temporal.PlainDate.compare(a, b)` which comes first; `===` and `<` are
  refused, see [`comparable-values`](#comparable-values).
- A field such as `year` or `dayOfWeek` is an `i64`, and so are
  `epochMilliseconds` and `epochNanoseconds`, which JavaScript gives as a
  `BigInt`. `total` gives a `number`.
- The counts of a duration are exact. JavaScript keeps them as `number`s, so
  past 2^53 it rounds them.
- Dates go as far as JavaScript's, from the year -271821 to 275760, but
  `epochNanoseconds` holds only the years 1678 to 2262: past them it throws,
  and `epochMilliseconds` works.
- The calendar is ISO 8601. `PlainYearMonth`, `PlainMonthDay`, other calendars
  and `toLocaleString` are not in the language: the host writes a date for a
  person's language. `relativeTo` as an object with fields has no time zone.
  An object that holds a field which JavaScript would read there and tsw would
  not, such as `calendar`, is refused.
- A date crosses to the host as itself, both ways, see
  [Values that cross to the host](#values-that-cross-to-the-host).

The program has no clock and no table of time zones. It asks the host, by host
functions in the namespace `Temporal` of the module's interface, and imports
only those it needs, so a host that answers the same makes a run give the same:

| host function | what it gives |
| --- | --- |
| `now(): i64` | the nanoseconds since 1970 began in UTC |
| `timeZone(): string` | the name of the person's time zone |
| `zoneName(zone: string): string \| null` | the name as the time zone database writes it, `null` for no such zone |
| `offset(zone: string, seconds: i64): i64` | the seconds that the zone is ahead of UTC at that second since 1970 |
| `transition(zone: string, seconds: i64, forward: boolean): i64 \| null` | the second of the first change after that one, or of the last one before it when `forward` is `false`; `null` for none |

`UTC` and a zone written as an offset, `+09:00`, never ask it. A program does
not declare these functions, and one compiled against a world that lacks one it
needs is refused, see [`host-from-world`](#host-from-world).

```ts example
export function lateCall(zone: string): boolean {
  const there = Temporal.Now.zonedDateTimeISO(zone);
  return there.hour < 9 || there.hour >= 18;
}

export function nextDay(at: string): string {
  return Temporal.ZonedDateTime.from(at).add({ days: 1 }).toString();
}
```

### `dates-are-temporal`

`Date` mixes a moment with the time zone of the machine, counts months from 0
and changes in place, so it is not in the language. `Temporal` has a type for
each of the things that `Date` stands for. The fix of `new Date()` and
`Date.now()` reads the clock with `Temporal.Now`.

```ts reject dates-are-temporal
export function minutesSince(start: i64): i64 {
  return idiv(Date.now() - start, 60000);
}
```

```ts fix dates-are-temporal
export function minutesSince(start: i64): i64 {
  return idiv(Temporal.Now.instant().epochMilliseconds - start, 60000);
}
```

## Values that cross to the host

Records, lists, tuples, maps, sets, dates and `T | null` cross between the
program and the host the way strings do, as the WebAssembly component model's canonical ABI lays them out.
That holds for the arguments and the result of an export, of a host function
or resource method and of a function value, and for the value of a host
Promise.

- Each type is one WIT type: `i64` is `s64`, `f64` is `f64`, `boolean` is
  `bool`, `string` is `string`, `T[]` and `readonly T[]` are `list<T>`, an
  object type is a `record` with the same fields in the same order, `T | null`
  is `option<T>`, and so is a field or parameter written with `?`, a string
  union is an `enum` whose cases are its members in order, a union of numbers
  is `Wit::Choice`, a number with the numbers it may be, a text type is
  `Wit::Form`, a string with the forms it may have, and a resource is its handle. A `tsw::Field` is a field or a parameter: its name, its type and
  whether it is written with `?`. A union written in place has no name,
  `Wit::Enum(None, ..)`, and is written in place again. `Output::interface` lists
  every import and export of the module with these types, the parameters'
  names, whether it is `async` and, for an export, the host functions a call
  of it can reach, and lists the named types they use. The module carries the
  same in its `tsw.interface` section.
- The host gets a copy of what the program gives it, so it only reads the
  program's own value. A world says so in its declarations: each record and
  list that goes to the host, as an argument of a host function or resource
  method, a result of the program's function or a result of an export, is
  written `Readonly<Row>` and `readonly T[]`, and it takes constants and
  other readonly values with no copy. A host function that the program
  declares itself takes them when its parameter is written that way. What
  comes from the host is the program's own copy and is written without
  `readonly`. `World::from_declarations` reads both, and refuses `readonly`
  on what comes from the host. The host does not see the difference: both are
  one WIT type, and a generic host function called with either is one import,
  `cell<i64[]>`.
- A function type is `Wit::Func`, its parameters, result and `async` as
  written, and in WIT text `func(n: s64) -> s64` or `async func() -> s64`.
  It crosses as one `i32` handle, flat and in memory, both ways and wherever
  a type can go (see [Functions and the host](#functions-and-the-host)).
- The other number types are their WIT types too: `i8`, `i16`, `i32` are
  `s8`, `s16`, `s32`, `u8` to `u64` are `u8` to `u64`, and `f32` is `f32`,
  wherever a type can go. Flat, a type of 32 bits or less is one wasm `i32`
  (`f32` is an `f32`) and a 64-bit one an `i64`. A small integer that comes
  in is cut to its type, as the canonical ABI does: a `u8` keeps its low 8
  bits and an `s8` takes them with their sign.
- A union of object types, `{ kind: "a"; ... } | { kind: "b"; ... }`,
  crosses like a record does, as a parameter or result, inside a record or list and as
  `T | null`, both ways: a WIT `variant` with one case per member, in the order
  written, each case's payload a record of that member's other fields (no
  payload for a member with none). `Output::interface` gives it as
  `Wit::Tagged`: its name if it has one, its `Tag` (the name of the field that tells the
  members apart, and whether its values are `true` and `false`) and each case
  with its fields. Flat, it is an `i32`
  case position followed by the places of the case's fields, each place the
  widest of what the cases put there (`i32` with `f32` is `i32`, any other two
  different types are `i64`) and the places a case does not fill are zero; in
  memory it is the case position in one byte (two past 256 cases, four past
  65,536) and the case's fields after it as a record, aligned to the largest
  case. A position past the last case stops the program where it comes in.
- A union of kinds, `string | i64 | null`, crosses both ways as `Wit::Union`, or as
  an `option` of one when it has `null`. The kinds stand in one fixed order,
  whatever order the program writes them in: text, number, boolean, `decimal`,
  function, list or tuple, object, `Map` or `Record`, `Set`, the dates, and an
  object of the host. It is
  laid out as a union of object types whose cases each hold one value: the place
  of the kind in that order, and then the value. A place past the last kind stops
  the program where it comes in. The host has one value of each kind to tell
  apart, so a Rust host takes an enum with `#[derive(Union)]`, whose cases each
  hold one value, or `Val`.
- Objects told apart by the fields they have, `{ user: string } | { team:
  string }`, are kinds of such a union too, one for each member, in the order of
  their field names. Each has a field that the others lack. A Rust host holds
  each in a case of its enum, a record of its own. A `Val` has exactly the fields
  of one member, where one that may be left out may be missing; one that fits no
  member is an error of the call, before it runs. An object with more fields goes
  to the host with those of its member.
- A type that holds itself, such as `type Node = { id: i64; kids: Node[] }`,
  crosses both ways as `Wit::Tree`, which holds the type once, with a
  `Wit::Node` where it comes again. Every object type, tuple and union on
  the way back to itself is one `i32`, flat and in memory: the
  address of a block of its own, laid out as always. The host makes such a block
  with `cabi_realloc`, and one that it did not make stops the program. A value
  may be 128 of these blocks deep, `tsw::MAX_DEEP`. A deeper one, or an object that
  holds itself, stops the program with a trap of kind `TrapKind::Deep` when the
  program gives it, and is an error of the call when the host does. A Rust host
  takes a `struct` or an `enum` that holds itself, through a `Vec` or a `Box`.
  WIT text has no such types, so a world that uses one, or a union of kinds, is
  written as tsw declarations.
- A `decimal` crosses as itself, exactly, both ways and wherever a number
  can: `Wit::Decimal`, declared `decimal`. Flat, it is two `i64`: the low 64
  bits of its 96-bit whole number, then the high 32 bits with the flags
  above them, its count of digits after the point in the low byte and its
  sign in the top bit; in memory those 16 bytes, aligned to 8. A Rust host
  gets `rust_decimal::Decimal` (`tsw_host::Decimal`). A zero has no sign, so
  a negative zero from the host comes in as zero. More than 28 digits after
  the point, a flag bit other than those, or a negative zero stops the
  program where it comes in, and the host refuses the same from the program.
  WIT text has no decimal, so a world that uses one is written as tsw
  declarations.
- A `Places` crosses as its count, an `i32` from 0 to 28: `Wit::Places`,
  declared `Places`, `tsw_host::Places` in a Rust host. A count past 28
  stops the program where it comes in.
- A tuple crosses as `Wit::Tuple`, a WIT `tuple<..>`, laid out as a record of
  its parts in order. A Rust host takes a Rust tuple of up to 8 parts, or
  `Val::Tuple`.
- A `Map`, a `Record` and a `Partial<Record<..>>` cross as `Wit::Map`, laid out
  as a list of the tuples of a key and a value, and a `Set` as `Wit::Set`, a
  list of its values. Both keep their order. A key that comes in twice stops the
  program where it comes in, and so does a `Record` that names its keys and lacks
  one of them. The keys of a `Record` are strings, an enum or a
  [union of whole numbers](#number-unions). WIT text has `map<k, v>` for a `Map`; a world that uses the others
  is written as tsw declarations. A Rust host takes `IndexMap<K, V>` or
  `BTreeMap<K, V>` for a `Map`, `Dict<..>` of either for a `Record`,
  `PartialDict<..>` for a `Partial` of one and `IndexSet<K>` or `BTreeSet<K>` for
  a `Set`. Rust's `HashMap` is not among them, since its order is another one
  in every run, and a program would see that.
- A date crosses as `Wit::Date`, which names its type, as whole numbers, each an
  `s64`: a `PlainDate` the days since 1970 began, a `PlainTime` the nanoseconds
  since midnight, a `PlainDateTime` both, an `Instant` the days and nanoseconds
  since 1970 began in UTC, a `ZonedDateTime` the zone's name as a string, those
  two, and the seconds that the zone is ahead of UTC then, and a `Duration` its
  ten counts from years to nanoseconds. One that the program could not have made
  stops it where it comes in: a day past the range of dates, a time past the end
  of the day, a zone that is no name or offset, a duration with mixed signs. A
  Rust host takes the types of the crate `jiff`: `civil::Date`, `civil::Time`,
  `civil::DateTime`, `Timestamp`, `ZonedDateTime` and `Span`. `jiff` holds the
  years -9999 to 9999 and has limits on each count of a `Span`, and a date or a
  duration past them that the program gives is an error of that call. A
  `ZonedDateTime` goes to Rust as its moment and its zone, whose offset `jiff`
  then takes from the table of time zones built into it, or from the system's
  when the embedder turns on its feature `tzdb-zoneinfo`. One that comes from Rust needs a
  zone with a name or with an offset of whole minutes.
- A value crosses as a copy, both ways. A record or list the program passes
  to the host is the host's own copy: what the host changes stays with the
  host, and the program's value does not change. One the host passes in is a
  new value in the program. So a `Cell<Row[]>` holds its own copy:
  `s.get()` gives a new copy each time, and changing that copy changes nothing
  in the cell until `s.set(...)`.
- Flat values: a record is its fields' flat values in order, a list is a
  pointer and a count, an `enum` is one `i32`, the position of its case, a
  union of numbers is its number, a text type is a string, and
  `T | null` is an `i32`, 0 for `null` and 1 for a
  value, followed by the flat values of `T` (zeros for `null`). When a
  function's parameters come to more than 16 flat values, the caller writes
  them to memory as a record of the parameters and passes one `i32` pointer
  instead, for a host function and an export alike. A result of more than one flat value goes through memory: a host
  function takes one more `i32` as its last parameter and writes the result
  there; an export returns a pointer to it.
- In memory, `s64`, `u64`, `f64` and a union of numbers take 8 bytes aligned
  to 8; `s32`,
  `u32` and `f32` 4 bytes aligned to 4; `s16` and `u16` 2 bytes aligned to
  2; `s8`, `u8` and `bool` one byte; a
  `string` or `list` two little-endian `u32`, the pointer and the count
  (bytes for a string, elements for a list), aligned to 4; a handle 4 bytes; a
  record its fields in order, each at its own alignment, the record aligned to
  its widest field and its size rounded up to that; `option<T>` one byte, then
  `T` at its alignment; an `enum` one byte, two aligned to 2 past 256
  cases, and four aligned to 4 past 65,536 cases.
- The host checks what the program hands it the same way: an address past
  the end of memory, a list whose elements would reach past it, and an option
  byte other than 0 or 1 are errors, and a `null` option's payload is never
  read.
- The host makes the elements of a list, and the block for parameters that
  go through memory, with `cabi_realloc(0, 0, align, size)`, as it makes the
  bytes of a string. The program checks every list that comes in: a pointer
  and a count that `cabi_realloc` did not give out together stop the program,
  and so do an option discriminant other than 0 or 1, flat or in memory, and
  an `enum` position past its last case, a number that a union of numbers
  does not have and a text without the form of its text type. A `bool` that comes in, flat or in
  memory, is `true` for any value but 0. Strings inside records and
  lists are checked as every string is.
- What the program writes for the host, an argument or a result, stays valid
  until the host function returns, and an export's result until the next call
  into the program.

```ts example
type Point = { x: i64; y: i64 };
type Row = { id: i64; name: string; done: boolean };
declare function point(k: i64): Point;
declare function rows(n: i64): Row[];
declare function total(rs: Row[]): i64;
declare function half(k: i64): i64 | null;
declare function applyAt(f: (p: Point) => i64): i64;

export function f(n: i64): i64 {
  const p = point(n);
  const rs = rows(n);
  rs.push({ id: p.x, name: "새", done: false });
  return total(rs) + (half(n) ?? -1) + applyAt((q) => q.x * q.y);
}
```

### `no-classes-across`

The host gets a copy, and a copy has no methods, so a class instance does
not cross. Pass a plain object type.

```ts reject no-classes-across
class Row {
  id: i64 = 0;
  name: string = "";
  done: boolean = false;
}

declare function total(rs: Row[]): i64;

export function f(n: i64): i64 {
  const r = new Row();
  r.id = n;
  return total([r]);
}
```

```ts fix no-classes-across
type Row = { id: i64; name: string; done: boolean };

declare function total(rs: Row[]): i64;

export function f(n: i64): i64 {
  return total([{ id: n, name: "", done: false }]);
}
```

### `stays-in-program`

A regular expression, a match and what goes through a `Map`, a `Set` or a text
stay in the program. Give the host the pattern's text, `x.source`, or a list of
what was found, `[...x]`. An object type with a method stays there too: give
the host one with a function in a field, `area: () => f64`. So does a `Map` or
a `Set` that finds objects or functions, since the host gets copies: give it a
list, `[...s]`.

```ts reject stays-in-program
export function words(text: string): RegExpExecArray | null {
  return /(\w+) (\w+)/.exec(text);
}
```

```ts fix stays-in-program
export function words(text: string): (string | null)[] | null {
  const m = /(\w+) (\w+)/.exec(text);
  return m === null ? null : [...m];
}
```

### `no-unknown-across`

`unknown` does not cross to the host, which needs to know what comes. Give the
host its text, `String(e)` or `JSON.stringify(x)`, or a type that says what it
is.

```ts reject no-unknown-across
declare function report(e: unknown): void;

export function run(n: i64): void {
  try {
    assert(n > 0);
  } catch (e) {
    report(e);
  }
}
```

```ts fix no-unknown-across
export function run(n: i64): string {
  try {
    assert(n > 0);
    return "done";
  } catch (e) {
    return String(e);
  }
}
```

## Result unions

- An operation that can fail returns a union whose members say which it is:
  `type Res = { kind: "ok"; value: i64 } | { kind: "err"; code: i64 }`.
- Test `kind` before reading the fields of one member: a `switch` with a case for
  every kind, each ending in `break`, `return` or `continue`, or
  `if (r.kind === "err") { return ...; }`, after which `r` is the other kind.
- A call whose result can be an error is stored and checked, never dropped.
- An error that the caller of a call need not handle at once is thrown
  instead, see [Errors](#errors). Bugs (impossible states) use
  `assert(cond)`, which stops the program.

### `check-kind-first`

A field that not every member of a union has is read only after a test says
which member it is. One that all have may be read at once. When its type
differs from kind to kind, the value is of each of those types: a `string` in
one and an `i64` in another give `string | i64`, a whole number in one and a
`number` in another a `number`. Where no such type holds them all, as with two
types of list, the test comes first, and so it does before such a field is set.

```ts reject check-kind-first
type R = { kind: "ok"; v: i64 } | { kind: "err"; code: i64 };

function get(n: i64): R {
  if (n > 0) {
    return { kind: "ok", v: n };
  }
  return { kind: "err", code: 2 };
}

export function value(n: i64): i64 {
  const r = get(n);
  return r.v;
}
```

```ts fix check-kind-first
type R = { kind: "ok"; v: i64 } | { kind: "err"; code: i64 };

function get(n: i64): R {
  if (n > 0) {
    return { kind: "ok", v: n };
  }
  return { kind: "err", code: 2 };
}

export function value(n: i64): i64 {
  const r = get(n);
  if (r.kind === "err") {
    return -r.code;
  }
  return r.v;
}
```

### `every-case`

A `switch` on the field that tells the members of a union apart has a case for
every member, or a `default`, and so has a `switch` on a string union.

```ts reject every-case
type R = { kind: "ok"; v: i64 } | { kind: "err"; code: i64 };

function get(n: i64): R {
  if (n > 0) {
    return { kind: "ok", v: n };
  }
  return { kind: "err", code: 2 };
}

export function value(n: i64): i64 {
  const r = get(n);
  switch (r.kind) {
    case "ok":
      return r.v;
  }
}
```

```ts fix every-case
type R = { kind: "ok"; v: i64 } | { kind: "err"; code: i64 };

function get(n: i64): R {
  if (n > 0) {
    return { kind: "ok", v: n };
  }
  return { kind: "err", code: 2 };
}

export function value(n: i64): i64 {
  const r = get(n);
  switch (r.kind) {
    case "ok":
      return r.v;
    case "err":
      return -r.code;
  }
}
```

### `default-last`

`default` is the last case of a `switch`. A case after it would be read as
part of the `default`, so the switch would take the wrong branch.

```ts reject default-last
type Size = "small" | "large";

export function weight(big: boolean): i64 {
  const s: Size = big ? "large" : "small";
  switch (s) {
    default:
      return 9;
    case "small":
      return 1;
  }
}
```

```ts fix default-last
type Size = "small" | "large";

export function weight(big: boolean): i64 {
  const s: Size = big ? "large" : "small";
  switch (s) {
    case "small":
      return 1;
    default:
      return 9;
  }
}
```

### `known-kind`

An object literal of a union names one of its members. A value that no member
has is a typo.

```ts reject known-kind
type R = { kind: "ok"; v: i64 } | { kind: "err"; code: i64 };

export function get(n: i64): i64 {
  const r: R = n > 0 ? { kind: "ok", v: n } : { kind: "error", code: 2 };
  return r.kind === "ok" ? r.v : -r.code;
}
```

```ts fix known-kind
type R = { kind: "ok"; v: i64 } | { kind: "err"; code: i64 };

export function get(n: i64): i64 {
  const r: R = n > 0 ? { kind: "ok", v: n } : { kind: "err", code: 2 };
  return r.kind === "ok" ? r.v : -r.code;
}
```

### `no-ignored-result`

A result that can be an error is never dropped.

```ts reject no-ignored-result
type R = { kind: "ok"; v: i64 } | { kind: "err"; code: i64 };

function save(n: i64): R {
  if (n > 0) {
    return { kind: "ok", v: n };
  }
  return { kind: "err", code: 2 };
}

export function run(n: i64): i64 {
  save(n);
  return n;
}
```

```ts fix no-ignored-result
type R = { kind: "ok"; v: i64 } | { kind: "err"; code: i64 };

function save(n: i64): R {
  if (n > 0) {
    return { kind: "ok", v: n };
  }
  return { kind: "err", code: 2 };
}

export function run(n: i64): i64 {
  const r = save(n);
  if (r.kind === "err") {
    return -r.code;
  }
  return n;
}
```

## Errors

- `throw`, `try`, `catch` and `finally` work as in JavaScript. `finally` runs
  on every way out, a `return`, `break`, `continue` or an error, and then that
  way goes on: a `finally` does not `return`, `break` or `continue` out of
  itself, see [`finally-goes-on`](#finally-goes-on). An error it throws takes
  the place of the one before. Any of them may hold an `await`.
- Only an `Error` is thrown, or an object of a class made from it. An `Error`
  has a `message` and a `name`, both strings; `new Error()` has an empty
  message. `stack` and `cause` are not there.
- `RangeError`, `TypeError` and `URIError` are classes made from `Error`, for a
  value out of its range, for one of the wrong kind and for a text that is no
  part of a web address. A date that is none throws a `RangeError`, and
  `decodeURIComponent` a `URIError`. The other error classes of JavaScript are not there: write
  `Error` or a class of your own.
- `class NotFound extends Error { ... }` adds fields and methods. Its
  constructor calls `super(message)` once, as a statement of its own, before
  it uses `this`; without a constructor it takes what the class it extends
  takes. It may give a field of that class a new first value, as in
  `name = "NotFound"`, and does not replace its methods.
- What `catch (e)` gets is `unknown`. `e instanceof NotFound` says which error
  it is, and `e` has that class where the test holds. `${e}` and `String(e)`
  write it as JavaScript does: `NotFound: no item 3`. `catch { ... }` leaves
  the name out.
- An `unknown` that holds something else is thrown on with `throw e` too; the
  program stops there when it is not an `Error`.
- A function whose result is `never` always throws. After a call of one, as a
  statement, the code goes on only where it was not called, as `tsc` reads it:
  the function writes `never`, and is called by its name or as `this.fail()`.
  A host function may say so too, `declare function refuse(words: string):
  never;`: the host refuses every call of it, now or at the `await` of a
  `Promise<never>`, and a `try` catches that as any other refusal. A program
  whose host returns from one all the same stops there. A method of a resource
  that returns `never` is called as `return doc.close();`.
- A stop is not an error, and no `catch` or `finally` sees it: a failed
  `assert`, an integer that does not fit its type, a division by zero, an
  index write out of range, memory or the run budget used up.
- The host may refuse a call of one of its functions or resource methods. The
  program sees that as an `Error` with the name and the message the host gave,
  thrown at the call, or at the `await` for an `async` one. A host function
  that fails in any other way stops the program.
- When the host runs a function of the program inside a call, an error that
  leaves the function goes on from the host's function as it is, so a `catch`
  around `list.forEach(f)` of the host sees the same object, unless the host
  handles the error itself.
- An error that nothing catches ends the call, and the host gets its name, its
  message and the place of its `throw`, or of the call that was refused.

```ts example
class NotFound extends Error {
  name = "NotFound";
  readonly id: i64;

  constructor(id: i64) {
    super(`no item ${id}`);
    this.id = id;
  }
}

function price(id: i64): i64 {
  if (id > 3) {
    throw new NotFound(id);
  }
  return id * 100;
}

export function label(id: i64): string {
  let tries = 0;
  try {
    tries += 1;
    return `${price(id)} won`;
  } catch (e) {
    if (e instanceof NotFound) {
      return `item ${e.id} is gone`;
    }
    throw e;
  } finally {
    tries += 1;
  }
}
```

### `throw-errors-only`

Only an `Error` or an object of a class made from it is thrown, so a `catch`
always has a message to show. The fix puts a string in an `Error`.

```ts reject throw-errors-only
export function check(n: i64): i64 {
  if (n < 0) {
    throw "below zero";
  }
  return n;
}
```

```ts fix throw-errors-only
export function check(n: i64): i64 {
  if (n < 0) {
    throw new Error("below zero");
  }
  return n;
}
```

### `finally-goes-on`

A `finally` runs to its end, and then the `return` or the error that led to it
goes on. JavaScript drops the error when the `finally` returns or leaves a
loop, and nobody hears of it.

A generator does not `yield` in a `finally` either. A loop that leaves early
runs the `finally` and takes no more values, so in JavaScript the `finally`
stops at the `yield` and the rest of it never runs.

```ts reject finally-goes-on
function price(id: i64): i64 {
  if (id > 3) {
    throw new Error("no item");
  }
  return id * 100;
}

export function total(id: i64): i64 {
  let sum = 0;
  try {
    sum = price(id);
  } finally {
    return sum;
  }
}
```

```ts fix finally-goes-on
function price(id: i64): i64 {
  if (id > 3) {
    throw new Error("no item");
  }
  return id * 100;
}

export function total(id: i64): i64 {
  let sum = 0;
  try {
    sum = price(id);
  } catch {
    sum = 0;
  }
  return sum;
}
```

### `caught-is-unknown`

Any error may reach a `catch`, so `e` is `unknown` and is tested with
`instanceof` before its fields are read. It is not taken apart in place, has
no other type written.

```ts reject caught-is-unknown
export function run(n: i64): string {
  try {
    if (n < 0) {
      throw new Error("below zero");
    }
    return "ok";
  } catch (e) {
    return e.message;
  }
}
```

```ts fix caught-is-unknown
export function run(n: i64): string {
  try {
    if (n < 0) {
      throw new Error("below zero");
    }
    return "ok";
  } catch (e) {
    return e instanceof Error ? e.message : "failed";
  }
}
```

### `super-once`

The constructor of a class with `extends` calls `super(...)` once, as a
statement of its own and not inside an `if` or a loop, before it uses `this`.

```ts reject super-once
class Failed extends Error {
  code: i64;

  constructor(code: i64) {
    this.code = code;
    super(`failed with ${code}`);
  }
}

export function run(n: i64): string {
  return new Failed(n).message;
}
```

```ts fix super-once
class Failed extends Error {
  code: i64;

  constructor(code: i64) {
    super(`failed with ${code}`);
    this.code = code;
  }
}

export function run(n: i64): string {
  return new Failed(n).message;
}
```

### `never-in-functions`

`never` is the type of what a function that always throws returns, and may be
the type of a parameter. Nothing holds it, so no field, list or `let` has it,
and it crosses to the host only as what a function returns. A `const` may, to
check that every case is handled: `const left: never = shape` compiles only
where no kind of `shape` is left, in the `default` of a `switch` or after the
last `if`, and otherwise the error names the kinds that are. `shape satisfies
never` says the same without a name. As a type argument it says that a value is
never there: a `Result<never>`, made by a function that only fails, goes where
a `Result<i64>` is asked for.

```ts reject never-in-functions
type Failed = { code: never };

export function run(n: i64): i64 {
  return n;
}
```

```ts fix never-in-functions
function fail(code: i64): never {
  throw new Error(`failed with ${code}`);
}

export function run(n: i64): i64 {
  if (n < 0) {
    fail(n);
  }
  return n;
}
```

## Classes

- `class Name { field: T = init; private f: T; readonly g: T; constructor(...) { this.f = ...; } method(...): T { ... } }`
- Every field gets a value: an initializer, or `this.f = ...` directly in the
  constructor body. The constructor reads a field only after it has its
  value, see [`field-set-before-read`](#field-set-before-read).
- A field with an initializer may leave its type out, `count = 0`, see
  [`write-types`](#write-types). A parameter of the constructor with `private`,
  `public` or `readonly` before it is a field too, see
  [`plain-parameters`](#plain-parameters).
- A class has at most one constructor, and it has a body. Its parameters take
  defaults, `?` and `...rest` as a function's do.
- Objects are made with `new Name(...)`, and methods are called as
  `x.m(...)`.
- A name that starts with `#`, `#items: T[] = []` or `#grow(): void { ... }`,
  is private: only the class's own code uses it, on `this` and on another
  object of the class, and the class may have a public member of the same name
  without the `#`. It is never after `?.`, as in TypeScript.
- `get` and `set` members run code when a name is read or set, see
  [`getters-and-setters`](#getters-and-setters). `static` members belong to
  the class, see [`static-members`](#static-members).
- With `private constructor(...)`, only the class makes its objects, in a
  static method.
- Functions are exported, classes are not.
- A class can take type parameters, `class Stack<T> { ... }`; see
  [Generics](#generics).

### `no-extends`

A class extends only `Error` or a class made from it, one declared above it,
see [Errors](#errors). Any other class shares code through a field or a
function. A field that the other class has keeps its type there, and a method
of it is not replaced. An `interface` does extend others, see
[Object types](#object-types).

```ts reject no-extends
class Base {
  n: i64 = 1;
}

class Child extends Base {}

export function f(): i64 {
  return 0;
}
```

```ts fix no-extends
class Base {
  n: i64 = 1;
}

class Child {
  base: Base = new Base();
}

export function f(): i64 {
  const c = new Child();
  return c.base.n;
}
```

### `implements-fits`

`class Box implements Sized` says that a `Box` goes where a `Sized` is asked,
and the compiler checks that it does: the class has every field and method of
the object type, public and with types that fit. A class may name several,
`implements Sized, Named`. A class goes where its fields and methods fit
without saying so too; `implements` puts the error at the class. An
`Iterable<T>` is no object type here, so a class with `*[Symbol.iterator]()`
does not name it.

```ts reject implements-fits
interface Sized {
  size(): i64;
}

class Box implements Sized {
  size(): string {
    return "one";
  }
}

export function f(): i64 {
  return 0;
}
```

```ts fix implements-fits
interface Sized {
  size(): i64;
}

class Box implements Sized {
  size(): i64 {
    return 1;
  }
}

class Pile implements Sized {
  parts: Sized[] = [];

  size(): i64 {
    return this.parts.reduce((sum, p) => sum + p.size(), 0);
  }
}

export function f(): i64 {
  const pile = new Pile();
  pile.parts.push(new Box(), { size: () => 5 });
  return pile.size();
}
```

### `instanceof-classes`

`x instanceof Box` says whether `new Box(...)` made `x`, and then `x` is a
`Box` in the code after the test. The left side is an object whose type a
`Box` fits, a union that has a `Box` among its kinds, an error or `unknown`.
The right side is a class without type parameters, or `Error`; for a union it
may be a class with type parameters, `Map`, `Set`, a date such as
`Temporal.PlainDate` or a class of the host too. A test that can never hold is an error: a class that
does not fit the type of `x`, or two classes where neither is made from the
other.

```ts reject instanceof-classes
class Late extends Error {}

class Full extends Error {}

function show(e: Late): string {
  return e instanceof Full ? "full" : "late";
}

export function run(): string {
  return show(new Late("too late"));
}
```

```ts fix instanceof-classes
class Late extends Error {}

class Full extends Error {}

function show(e: Error): string {
  return e instanceof Full ? "full" : "late";
}

export function run(): string {
  return show(new Late("too late"));
}
```

### `object-methods`

A method written in an object literal is a function under a name, so it has no
`this`. It uses the names around it. An object whose methods share something
that changes is a class.

```ts reject object-methods
export function run(n: i64): i64 {
  const box = {
    n,
    twice() {
      return this.n * 2;
    },
  };
  return box.twice();
}
```

```ts fix object-methods
export function run(n: i64): i64 {
  const box = {
    n,
    twice() {
      return n * 2;
    },
  };
  return box.twice();
}
```

### `no-abstract`

What several classes share is written as an `interface`, and each of them
`implements` it.

```ts reject no-abstract
abstract class Shape {
  abstract area(): number;
}

export function f(): i64 {
  return 0;
}
```

```ts fix no-abstract
interface Shape {
  area(): number;
}

class Square implements Shape {
  side: number;
  constructor(side: number) {
    this.side = side;
  }
  area(): number {
    return this.side * this.side;
  }
}

export function f(): number {
  const s: Shape = new Square(3);
  return s.area();
}
```

### `no-enum`

A union of texts does what an `enum` does: a `switch` has every member, and
`parseJson` and the host read the names.

```ts reject no-enum
enum Color {
  Red,
  Blue,
}

export function f(n: i64): i64 {
  return n;
}
```

```ts fix no-enum
type Color = "red" | "blue";

export function f(n: i64): string {
  const c: Color = n > 0 ? "red" : "blue";
  return c;
}
```

### `one-signature`

A function or a method has one list of parameters. One that is called in
several ways has a parameter with `?` or a default, or takes a union.

```ts reject one-signature
function shown(n: i64): string;
function shown(n: i64, unit: string): string;
function shown(n: i64, unit?: string): string {
  return `${n}${unit ?? ""}`;
}

export function f(n: i64): string {
  return shown(n, "px");
}
```

```ts fix one-signature
function shown(n: i64, unit?: string): string {
  return `${n}${unit ?? ""}`;
}

export function f(n: i64): string {
  return shown(n, "px");
}
```

### `static-members`

`static make(): Box { ... }` is a function that belongs to the class, and
`static readonly LIMIT = 5` is a constant of it, made like a module constant.
Both are used by the name of the class, `Box.make()`, and `this` in a static
method is the class. They see the private parts of the class, and a private one
is used only in the class. An object is made by the class's name, `new Box()`,
not `new this()`. A class that extends an error class gives its static members
names of their own. A static method of a generic class takes type parameters
of its own. A static field that can change would be a module
variable, which tsw does not have, and there are no static getters, setters or
blocks.

```ts reject static-members
class Counter {
  static start: i64 = 0;
}

export function f(): i64 {
  return Counter.start;
}
```

```ts fix static-members
class Counter {
  static readonly start: i64 = 0;

  static from(n: i64): Counter {
    return new Counter(n < this.start ? this.start : n);
  }

  readonly n: i64;

  private constructor(n: i64) {
    this.n = n;
  }
}

export function f(): i64 {
  return Counter.from(3).n + Counter.start;
}
```

### `getters-and-setters`

`get area(): i64 { ... }` runs each time `box.area` is read, and
`set width(to: i64) { ... }` each time `box.width` is set. A name that is only
read needs only a getter. A type written on one of the two serves for both. A
getter may give another value at each read, so a test of `box.last` says
nothing about the next read: keep the value first, `const last = box.last;`,
and test that. A getter does not wait, and an object literal has none.

```ts reject getters-and-setters
class Box {
  w: i64 = 2;

  get area(): i64 {
    return this.w * this.w;
  }
}

export function f(): i64 {
  const box = new Box();
  box.area = 9;
  return box.area;
}
```

```ts fix getters-and-setters
class Box {
  #w: i64 = 2;

  get w(): i64 {
    return this.#w;
  }

  set w(to) {
    this.#w = to < 0 ? 0 : to;
  }

  get area(): i64 {
    return this.#w * this.#w;
  }
}

export function f(): i64 {
  const box = new Box();
  box.w = 3;
  box.w += 1;
  return box.area;
}
```

### `no-detached-method`

A method is called, never taken as a value: not of a class, nor of an object
type that has one. A field that holds an arrow function is a value.

Functions of the language are called too, but for those that take one number or
text, or two, and always the same: the functions of `Math`,
`Number.isInteger` and the like, `parseF64`, `encodeURIComponent` and
`decodeURIComponent`. `xs.map(String)` and `xs.filter(Boolean)` stand as they
are. `Math.max`, `Math.min` and `Math.hypot` take any count, so they are written
with the numbers they get, `(a, b) => Math.max(a, b)`: `xs.reduce(Math.max)` gives
`NaN` in JavaScript, which passes the place and the list as well. `parseI64`
takes a base, which `map` would fill with the place, so it is
`(x) => parseI64(x)`.

```ts reject no-detached-method
class Box {
  n: i64 = 3;

  get(): i64 {
    return this.n;
  }
}

export function f(): i64 {
  const b = new Box();
  const g = b.get;
  return 0;
}
```

```ts fix no-detached-method
class Box {
  n: i64 = 3;

  get(): i64 {
    return this.n;
  }
}

export function f(): i64 {
  const b = new Box();
  return b.get();
}
```

### `private-stays-inside`

```ts reject private-stays-inside
class Box {
  private n: i64 = 3;
}

export function f(): i64 {
  return new Box().n;
}
```

```ts fix private-stays-inside
class Box {
  private n: i64 = 3;

  get(): i64 {
    return this.n;
  }
}

export function f(): i64 {
  return new Box().get();
}
```

### `readonly-set-once`

A `readonly` field is set only by its initializer or the constructor.

```ts reject readonly-set-once
class Box {
  readonly n: i64 = 1;
}

export function f(): i64 {
  const b = new Box();
  b.n = 2;
  return b.n;
}
```

```ts fix readonly-set-once
class Box {
  readonly n: i64;

  constructor(n: i64) {
    this.n = n;
  }
}

export function f(): i64 {
  const b = new Box(2);
  return b.n;
}
```

### `field-needs-value`

A field whose type takes `null` still says so, `note: string | null = null`,
and `tsw fix` adds it.

```ts reject field-needs-value
class Box {
  n: i64;

  constructor() {}
}

export function f(): i64 {
  return 0;
}
```

```ts fix field-needs-value
class Box {
  n: i64;

  constructor() {
    this.n = 0;
  }
}

export function f(): i64 {
  return new Box().n;
}
```

### `field-set-before-read`

A field with no initializer holds nothing until the constructor's
`this.f = ...` line, so the constructor reads it, or changes it with `+=`,
only after that line. Until every such field is set, the constructor uses
`this` only to read or set a field: it does not call a method on `this`, read a
field that holds an arrow function which uses `this`, pass
it, keep it in a name or take fields out of it with `const { f } = this`, in
its own code or in a function it makes, since the code that gets `this` could
read a field that holds nothing. A field's initializer reads only the fields
declared above it.

```ts reject field-set-before-read
class Label {
  text: string;

  constructor(name: string) {
    this.text += name;
  }
}

export function f(): string {
  return new Label("a").text;
}
```

```ts fix field-set-before-read
class Label {
  text: string = "";

  constructor(name: string) {
    this.text += name;
  }
}

export function f(): string {
  return new Label("a").text;
}
```

### `new-for-classes`

A class value is made with `new`, not with an object literal.

```ts reject new-for-classes
class Point {
  x: i64 = 0;
}

export function f(): i64 {
  const p: Point = { x: 1 };
  return p.x;
}
```

```ts fix new-for-classes
class Point {
  x: i64 = 0;
}

export function f(): i64 {
  const p = new Point();
  p.x = 1;
  return p.x;
}
```

### `this-in-methods`

```ts reject this-in-methods
export function f(): i64 {
  return this.x;
}
```

```ts fix this-in-methods
class Box {
  x: i64 = 4;

  f(): i64 {
    return this.x;
  }
}

export function f(): i64 {
  return new Box().f();
}
```

## Generics

- Object types, interfaces, classes, methods and functions take type
  parameters: `type Box<T> = { v: T }`, `interface Page<T> { items: T[] }`,
  `class Stack<T> { ... }`, `function first<T>(xs: T[]): T | null`. A
  plain alias works too, `type List<T> = T[]`, and so does a result union,
  `type Outcome<T> = { kind: "ok"; value: T } | { kind: "err"; msg: string }`.
- A method of a class takes type parameters of its own beside those of its
  class: `class Shelf<T> { map<U>(f: (x: T) => U): Shelf<U> { ... } }`. Which
  method runs is known when the program compiles, so one with type parameters
  of its own does not stand for a method that an interface asks for.
- A function or an arrow inside another function may be generic too,
  `const pair = <T,>(x: T): T[] => [x, x]`, and uses the variables around it as
  any other does. One that uses such variables calls itself only with its own
  type parameters.
- Type arguments are any type: `i64`, `f64`, `boolean`, `string`, object
  types, classes, arrays, `T | null`, resources, and other generic types,
  `Box<Box<i64>>`, `Pair<i64, string>[]`. A generic type can hold itself
  through an array or `| null`, `type Tree<T> = { v: T; kids: Tree<T>[] }`.
- A type parameter says what it needs with `extends`, its constraint:
  `<T extends { id: string }>`, `<K extends string>`, `<K extends keyof T>`,
  `<T extends Shape>`. The body may use what the constraint promises, and a
  type argument that does not keep the promise is an error where it is given.
  A string and a list keep `{ length: number }`, and `unknown[]` is a list of
  anything.
- A type parameter may have a default, `<T = i64>`, which is used where the
  type argument is left out: `Box` is then `Box<i64>`. The ones with a default
  come last.
- A generic type is written with its type arguments, `Box<i64>`, unless each
  has a default.
- A call writes the type arguments, `first<i64>(xs)`, or leaves them out,
  `first(xs)`. They come from the arguments first, then from the type that the
  result is given to, then from what an arrow function returns, then from the
  default, and at last from the constraint. `new` works the same way,
  `new Stack<i64>()` or `new Node(x, null)`. A list or an object written as an
  argument may also take the type of that place, so `new Set(["read"])` is a
  `Set<Action>` where one is asked for, with `type Action = "read" | "edit"`.
- A parameter that extends strings, numbers, booleans or `keyof T` takes a
  literal as its own type: with `K extends string`, `tag("a")` has `K` as
  `"a"`, and with `K extends keyof T`, `pick(row, "id")` gives a `T["id"]`.
- With `x: T` and `k: K`, where `K extends keyof T`, `x[k]` reads a `T[K]` and
  `x[k] = v` sets one. `{ ...x, name: "b" }` of an `x: T` is a `T` again when
  the constraint has a field `name` of that type, and so are
  `{ ...x, ...changes }` with `changes: Partial<T>` and `{ ...x, [k]: v }` with
  `v: T[K]`. `{}` is a `Partial<T>`, and `{} as Record<K, V>` starts a record
  whose keys, a `K extends string`, come while the program runs.
- A type argument can be readonly, `Box<Readonly<Point>>`, and a parameter
  can be read through `Readonly<Box<T>>`, `readonly T[]` or
  `ReadonlyArray<T>`. A `T` taken from a readonly argument stays readonly:
  `first(xs)` with `xs: readonly Point[]` returns `Readonly<Point>`.
- Each use with its own type arguments is compiled as if it were written out
  by hand: `Box<i64>` and `Box<string>` are two object types, and
  `first<i64>` and `first<string>` are two functions. Nothing is boxed and
  no type is looked up while the program runs.
- The body of a generic function, class or type is checked once for every type
  that its parameters may be, whether anything uses it or not. A `T` without a
  constraint may be anything, so the body can keep it, pass it on, compare it
  and test it with `typeof`, but not read a field of it.
- An `x` of type `T extends string | i64` is a number after
  `typeof x === "number"`. Where the other kinds are only ruled out, as after
  `if (typeof x === "string") return`, it goes wherever a number is asked for,
  `const n: i64 = x`, but is not calculated with, as in TypeScript.
- It is then compiled for each set of type arguments, and a type can still ask
  for more than the constraint says: `${x}` writes a number and not an object.
  The error then names the use and where it is,
  `in \`label<Point>\` called at 12:3: ...`. A test that is always the same for
  one type argument is no error there, and the code behind it is left out.
- `T | null` where `T` is already `X | null` is `X | null`.

### `type-constraints`

The body of a generic uses only what every type its parameter may be has.

```ts reject type-constraints
function nameOf<T>(x: T): string {
  return x.name;
}

export function f(): i64 {
  return nameOf({ name: "ab" }).length;
}
```

```ts fix type-constraints
function nameOf<T extends { name: string }>(x: T): string {
  return x.name;
}

export function f(): i64 {
  return nameOf({ name: "ab" }).length;
}
```

### `outside-constraint`

What a parameter `extends` is what every type argument must be. `object` is any
object, list or function, so `T extends object` refuses a number and a text.

```ts reject outside-constraint
function longest<T extends { length: i64 }>(a: T, b: T): T {
  return a.length < b.length ? b : a;
}

export function f(): i64 {
  return longest(1, 2);
}
```

```ts fix outside-constraint
function longest<T extends { length: i64 }>(a: T, b: T): T {
  return a.length < b.length ? b : a;
}

export function f(): i64 {
  return longest("ab", "abc").length;
}
```

### `generic-needs-arguments`

```ts reject generic-needs-arguments
type Box<T> = { v: T };

export function f(): i64 {
  const b: Box = { v: 2 };
  return b.v;
}
```

```ts fix generic-needs-arguments
type Box<T> = { v: T };

export function f(): i64 {
  const b: Box<i64> = { v: 2 };
  return b.v;
}
```

### `write-type-arguments`

A type parameter that no argument tells is written at the call. An empty list
or a `null` inside an argument tells nothing, and what stands beside it does:
`depth({ value: 4, kids: [] })`. So is one
whose argument was narrowed just before, `cell<Size>(s)` after
`if (s === "small")`, since the call would be made for `"small"` alone.

```ts reject write-type-arguments
function empty<T>(): T[] {
  return [];
}

export function f(): i64 {
  const xs = empty();
  return xs.length;
}
```

```ts fix write-type-arguments
function empty<T>(): T[] {
  return [];
}

export function f(): i64 {
  const xs = empty<i64>();
  return xs.length;
}
```

### `generic-depth`

A generic that uses itself with a bigger type argument would make a new copy
for ever, so a chain of uses stops at 64.

```ts reject generic-depth
function nest<T>(x: T, n: i64): i64 {
  if (n <= 0) {
    return 0;
  }
  return 1 + nest<T[]>([x], n - 1);
}

export function f(n: i64): i64 {
  return nest(1, n);
}
```

```ts fix generic-depth
function nest<T>(x: T, n: i64): i64 {
  if (n <= 0) {
    return 0;
  }
  return 1 + nest<T>(x, n - 1);
}

export function f(n: i64): i64 {
  return nest(1, n);
}
```

### `type-parameter-not-value`

A type parameter is only a type; nothing of it is left when the program
runs.

```ts reject type-parameter-not-value
function make<T>(x: T): T {
  const k = T;
  return x;
}

export function f(): i64 {
  return make(1);
}
```

```ts fix type-parameter-not-value
function make<T>(x: T): T {
  return x;
}

export function f(): i64 {
  return make(1);
}
```

### `no-generic-export`

The host calls an exported function with fixed types.

```ts reject no-generic-export
export function same<T>(x: T): T {
  return x;
}
```

```ts fix no-generic-export
function same<T>(x: T): T {
  return x;
}

export function sameI64(x: i64): i64 {
  return same(x);
}
```

### `no-generic-methods`

A method of an object type, or of a class of the host, has no type parameters
of its own: which one runs is known only when the program runs, and a generic is
compiled for each type argument before that. The type takes the parameter.

```ts reject no-generic-methods
interface Shelf {
  put<T>(x: T): i64;
}

export function f(): i64 {
  const shelf: Shelf = { put: (x) => 1 };
  return shelf.put("a");
}
```

```ts fix no-generic-methods
interface Shelf<T> {
  put(x: T): i64;
}

export function f(): i64 {
  const shelf: Shelf<string> = { put: (x) => 1 };
  return shelf.put("a");
}
```

### `no-generic-arrow`

A function used as a value has one type. A generic one has a name, and an arrow
that calls it is the value.

```ts reject no-generic-arrow
export function f(): i64 {
  return [1, 2].map(<T,>(x: T): T => x).length;
}
```

```ts fix no-generic-arrow
export function f(): i64 {
  const same = <T,>(x: T): T => x;
  return [1, 2].map((x) => same(x)).length;
}
```

### `generic-local`

A generic function inside another that uses the variables around it calls
itself with its own type parameters. To call itself with other types it takes
those variables as parameters.

```ts reject generic-local
export function f(n: i64): i64 {
  function deep<T>(x: T, left: i64): i64 {
    return left > 0 ? deep<string>("a", left - 1) : n;
  }
  return deep(1, 2);
}
```

```ts fix generic-local
export function f(n: i64): i64 {
  function deep<T>(x: T, left: i64, n: i64): i64 {
    return left > 0 ? deep<string>("a", left - 1, n) : n;
  }
  return deep(1, 2, n);
}
```

### `no-conditional-types`

```ts reject no-conditional-types
type Item<T> = T extends string ? string : i64;

export function f(): i64 {
  return 0;
}
```

```ts fix no-conditional-types
type Item = i64;

export function f(): Item {
  return 0;
}
```

### `no-mapped-types`

Where every key has the same type, `{ [K in Plan]: number }`, a `Record<Plan,
number>` says it, and `tsw fix` writes that. A type that differs by key is
written out.

```ts reject no-mapped-types
type Point = { x: i64; y: i64 };
type Flags<T> = { [K in keyof T]: boolean };

export function f(): i64 {
  return 0;
}
```

```ts fix no-mapped-types
type Point = { x: i64; y: i64 };
type Flags = { x: boolean; y: boolean };

export function f(): i64 {
  const fl: Flags = { x: true, y: false };
  return fl.x ? 1 : 0;
}
```

## Host resources and async

- The host functions and resources in this document, such as `later`,
  `laterAsync`, `applyNow`, `loadNum`, `getItem` and `Item`, are the test
  host's, named only for the examples. An app's host gives its own, in its
  world (see [`export-matches-world`](#export-matches-world)), and an app
  declares and calls only those, as the world writes them (see
  [`host-from-world`](#host-from-world)). Do not copy these names into an app.
- The host gives resources, `declare class Item { price(): i64; }` (methods
  only), plain functions, `declare function getNum(k: i64): i64;`, and async
  functions, `declare function loadItem(id: i64): Promise<Item>;`. The result
  of a host Promise is any value that can cross to the host (see
  [Values that cross to the host](#values-that-cross-to-the-host)).
- A host function, and a function type on its parameter, takes every
  argument: its parameters have no `?`, default, `...rest` or `this`.
- A resource method can be async, `declare class Win { pick(kind: string):
  Promise<i64>; }`, and is awaited like an async host function,
  `const n = await w.pick("file");`. It imports `[method]Win.pick`, which
  takes the resource first, and `[result][method]Win.pick`, and in the world
  it is `pick: async func(kind: string) -> s64;`. Freeing the resource while
  the call waits, by the host or by `drop(w)` in the program, does not stop
  the call: the host's answer resumes it, and a later use of the freed
  handle stops the program there. Only the host dropping the waiting task
  ends a call that waits.
- A resource is given back with `drop(x)` once it is no longer needed. A
  resource kept in state or used by a function the host keeps stays valid
  until it is dropped (see
  [Functions and the host](#functions-and-the-host)).
- Your own functions and methods can be `async` and return `Promise<T>`.
- `await` waits for a call of an async function, wherever an expression can
  stand: `const a = await loadItem(id);`, `sum += await price(id);`,
  `return (await load(id)).name;`, `if (await allowed()) { ... }`,
  `while (await more()) { ... }`. As in JavaScript, what stands before the
  `await` is worked out before the wait and what stands after it afterwards,
  so in `total + (await price(id))` the `total` is the one from before. A
  compound change of a field or an element does not wait in the middle, see
  [`wait-before-change`](#wait-before-change). A Promise is never stored,
  passed or `.then`-ed.
- `await Promise.all([...])` begins several calls and waits for all of them
  (see [`promise-all`](#promise-all)).
- A resource and a host function can take type parameters,
  `declare class Cell<T> { get(): T; set(v: T): void; }` and
  `declare function cell<T>(v: T): Cell<T>;`. The host has no generics,
  so each use with its own type arguments is its own set of imports, named
  with the type arguments written as in error messages: `Cell<i64>` imports
  `[method]Cell<i64>.get`, `[method]Cell<i64>.set` and
  `[resource-drop]Cell<i64>`, and `cell<i64>` imports `cell<i64>`.
  Nested types are spelled the same way, `cell<Box<string>[]>`, and
  several type arguments are separated by `, `. The host provides each set
  the program uses.
- Host functions can be grouped in a namespace,
  `declare namespace app { function scale(k: i64): i64; }`, and called as
  `app.scale(k)`. A namespace holds only bodiless functions: plain, async and
  generic ones (see [`namespace-for-host`](#namespace-for-host)). Each
  namespace is its own wasm import module: `app.scale` imports `scale` from
  module `app`, an async one `[result]load` from it, and a generic one
  `same<i64>`. Functions outside a namespace stay in module `host`. Two
  namespaces can hold functions of the same name. A namespace's name is not
  also the name of a function, type, interface or class. A namespace written
  twice in one file is one namespace. A namespace exported from a file is
  imported by name, `import { app } from "./app.ts";`, or another file declares
  the ones it calls itself (see [`one-host-name`](#one-host-name)). In error messages and in the world a
  namespaced function is named `app.scale`.

### `export-matches-world`

A host can give the compiler its WIT world, with `tsw::compile_for(src,
&world)` or `tsw::compile_files_for`, and `tsw::World::parse` reads one from
text. The compiler then checks the program's exports against it: every export
the world names is there, with the same parameters and result, `async` exactly
when the world's function is an `async func`, and the program exports nothing
else. Types are the same when their shapes are: their names do not count, and
`T | null` in the world is also a field or parameter written with `?`, which WIT
text cannot say. The reader takes `export name: func(...) -> T;` and
`export name: async func(...) -> T;`, the same with `import`, the types
`s8`, `s16`, `s32`, `s64`, `u8`, `u16`, `u32`, `u64`, `f32`, `f64`,
`bool`, `string`, `list<T>` and
`option<T>`, and `record`,
`enum`, `variant`, `resource` and `type` definitions. A `variant` is a tagged
union: each case is a kind, and a case with a payload has one field, named
after the case, so `variant source { text(string), none }` is
`{ kind: "text"; text: string } | { kind: "none" }`. A resource lists its
methods, `resource Item { price: func() -> s64; }`. WIT has no function types and no
generics, so tsw reads three additions: a parameter of an import can be
`func(...) -> T` or `async func(...) -> T`, a function the host takes, and an
import or a resource can have type parameters, `resource Cell<T> { get:
func() -> T; }` and `import cell<T>: func(v: T) -> Cell<T>;`, and
`export *;` lets the program export other functions than the ones the world
names. Those have the types the program gives them, and the host reads them
from the module's interface; the exports the world does name must still be
there and fit.
An interface import, `import app: interface { scale: func(k: s64) -> s64; }`,
gives its functions to the namespace `app`, and the program declares them in
`declare namespace app { ... }`.
`World::declarations` writes the world as text: each `record` and `enum`
first as a `type` under its world name, `type row = { id: i64; name: string };`
and `type tone = "quiet" | "loud";`, a union of numbers that a host names
as `type priority = 1 | 2 | 3;` and a text type as
``type width = "auto" | `${number}px`;``, then each resource as a `declare class`,
each import as a `declare function` (one `declare namespace` block for each
interface), and last each export as `export declare function`, the function
the host calls and the app defines. A world with `export *;` ends with
`export * from "app";`. The lines after a type use its name, as in
`Cell<row>` for the world's `Cell<row>`. A world built by a host can also
hold generic records and tagged unions, written once with their type
parameters, `type Sides<T> = { top: T; end: T; bottom: T; start: T };`, and
used with their arguments, `declare function padding(value: Sides<f64>):
void;`. `World::from_declarations` reads
that text back into the same world, so a world written to a file is a world
again. A program compiled against a world sees the world's types, resources
and imports as if they came first in its text; lines, columns and trap sites
still count from the program's own first line. In this document's examples
the world is written in `// world:` comments.

A function the world calls without `async` returns at once. To wait on the host
from it, hand an `async` arrow to a host function that takes a function
returning `Promise`.

```ts reject export-matches-world
// world: world app {
// world:   import loadNum: async func(k: s64) -> s64;
// world:   export total: func(n: s64) -> s64;
// world: }
export async function total(n: i64): Promise<i64> {
  const v = await loadNum(n);
  return v;
}
```

```ts fix export-matches-world
// world: world app {
// world:   import laterAsync: func(f: async func() -> s64);
// world:   import loadNum: async func(k: s64) -> s64;
// world:   export total: func(n: s64) -> s64;
// world: }
export function total(n: i64): i64 {
  laterAsync(async () => {
    const v = await loadNum(n);
    return v;
  });
  return n;
}
```

### `host-from-world`

With a world, the app sees the world's declarations and declares no host
function, resource or world type itself. A `declare function`, `declare
class`, `declare namespace` function, `type` or `interface` that the world
already declares is stopped, and the fix drops it. A function the world does
not give does not exist when the app runs, so the compiler stops at its
declaration and names what the world gives, nearest name first: call one of
those, or write the step in the app. A resource the world does not give is
stopped the same way.

```ts reject host-from-world
// world: world app {
// world:   import laterAsync: func(f: async func() -> s64);
// world:   import loadNum: async func(k: s64) -> s64;
// world:   export arm: func(k: s64);
// world: }
declare function runAsync(f: () => Promise<i64>): void;

export function arm(k: i64): void {
  runAsync(async () => {
    const n = await loadNum(k);
    return n;
  });
}
```

```ts fix host-from-world
// world: world app {
// world:   import laterAsync: func(f: async func() -> s64);
// world:   import loadNum: async func(k: s64) -> s64;
// world:   export arm: func(k: s64);
// world: }
export function arm(k: i64): void {
  laterAsync(async () => {
    const n = await loadNum(k);
    return n;
  });
}
```

### `namespace-for-host`

A `declare namespace` groups host functions, and nothing else: no classes,
types, values or bodies. A namespace without `declare` is not supported.
Declare a resource or a type at the top level, and write the app's own
functions outside the namespace.

```ts reject namespace-for-host
declare namespace app {
  function half(k: i64): i64 | null;
  class Item {
    price(): i64;
  }
}

export function f(k: i64): i64 {
  return app.half(k) ?? 0;
}
```

```ts fix namespace-for-host
declare namespace app {
  function half(k: i64): i64 | null;
}

export function f(k: i64): i64 {
  return app.half(k) ?? 0;
}
```

### `no-new-resource`

Only the host makes resources.

```ts reject no-new-resource
declare class Item {
  price(): i64;
}

export function f(): i64 {
  const it = new Item();
  return 0;
}
```

```ts fix no-new-resource
declare class Item {
  price(): i64;
}

declare function getItem(k: i64): Item;

export function f(k: i64): i64 {
  const it = getItem(k);
  const p = it.price();
  drop(it);
  return p;
}
```

### `known-method`

```ts reject known-method
declare class Item {
  price(): i64;
}

declare function getItem(k: i64): Item;

export function f(k: i64): i64 {
  return getItem(k).cost();
}
```

```ts fix known-method
declare class Item {
  price(): i64;
}

declare function getItem(k: i64): Item;

export function f(k: i64): i64 {
  const it = getItem(k);
  const p = it.price();
  drop(it);
  return p;
}
```

### `drop-resources-only`

`drop` gives a resource back to the host. Other values need no `drop`.

```ts reject drop-resources-only
export function f(n: i64): i64 {
  drop(n);
  return 0;
}
```

```ts fix drop-resources-only
export function f(n: i64): i64 {
  return 0;
}
```

### `await-in-async`

Only an async function waits. A function that is not async does not call an
async function at all: make it `async`, or, where the host calls it and wants it
to return at once, hand an `async` arrow that awaits to a host function that
takes a function returning `Promise`.

```ts reject await-in-async
declare function loadNum(k: i64): Promise<i64>;

export function f(k: i64): i64 {
  const a = await loadNum(k);
  return a;
}
```

```ts fix await-in-async
declare function loadNum(k: i64): Promise<i64>;

export async function f(k: i64): Promise<i64> {
  const a = await loadNum(k);
  return a;
}
```

### `no-floating-promise`

Every call that returns a Promise is awaited.

```ts reject no-floating-promise
declare function loadNum(k: i64): Promise<i64>;

export async function f(k: i64): Promise<i64> {
  loadNum(k);
  return 0;
}
```

```ts fix no-floating-promise
declare function loadNum(k: i64): Promise<i64>;

export async function f(k: i64): Promise<i64> {
  await loadNum(k);
  return 0;
}
```

### `no-stored-promise`

```ts reject no-stored-promise
declare function loadNum(k: i64): Promise<i64>;

export async function f(k: i64): Promise<i64> {
  const p = loadNum(k);
  return 0;
}
```

```ts fix no-stored-promise
declare function loadNum(k: i64): Promise<i64>;

export async function f(k: i64): Promise<i64> {
  const v = await loadNum(k);
  return v;
}
```

### `no-promise-parameter`

```ts reject no-promise-parameter
export async function f(p: Promise<i64>): Promise<i64> {
  return 0;
}
```

```ts fix no-promise-parameter
declare function loadNum(k: i64): Promise<i64>;

export async function f(k: i64): Promise<i64> {
  const v = await loadNum(k);
  return v;
}
```

### `no-then`

```ts reject no-then
declare function loadNum(k: i64): Promise<i64>;

export async function f(k: i64): Promise<i64> {
  loadNum(k).then();
  return 0;
}
```

```ts fix no-then
declare function loadNum(k: i64): Promise<i64>;

export async function f(k: i64): Promise<i64> {
  const v = await loadNum(k);
  return v;
}
```

### `await-async-methods`

An async method is awaited like any other async call.

```ts reject await-async-methods
declare function loadNum(k: i64): Promise<i64>;

class Box {
  async load(k: i64): Promise<i64> {
    const v = await loadNum(k);
    return v;
  }
}

export async function f(k: i64): Promise<i64> {
  const b = new Box();
  const n = b.load(k);
  return 0;
}
```

```ts fix await-async-methods
declare function loadNum(k: i64): Promise<i64>;

class Box {
  async load(k: i64): Promise<i64> {
    const v = await loadNum(k);
    return v;
  }
}

export async function f(k: i64): Promise<i64> {
  const b = new Box();
  const n = await b.load(k);
  return n;
}
```

### `await-async-only`

`await` is only for calls that return a Promise.

```ts reject await-async-only
function g(): i64 {
  return 1;
}

export async function f(): Promise<i64> {
  const n = await g();
  return n;
}
```

```ts fix await-async-only
function g(): i64 {
  return 1;
}

export function f(): i64 {
  const n = g();
  return n;
}
```

### `wait-before-change`

`this.total += await price(id)` reads `this.total`, waits, and then sets it.
Another call that changes `this.total` in the meantime loses its change. So the
wait comes first and the change after it. A variable of the function itself can
change this way, `sum += await price(id)`, and so can a field that is set
whole, `this.total = await price(id)`.

```ts reject wait-before-change
declare function loadNum(k: i64): Promise<i64>;

class Basket {
  total: i64 = 0;

  async add(k: i64): Promise<void> {
    this.total += await loadNum(k);
  }
}

export async function f(k: i64): Promise<i64> {
  const b = new Basket();
  await b.add(k);
  return b.total;
}
```

```ts fix wait-before-change
declare function loadNum(k: i64): Promise<i64>;

class Basket {
  total: i64 = 0;

  async add(k: i64): Promise<void> {
    const price = await loadNum(k);
    this.total += price;
  }
}

export async function f(k: i64): Promise<i64> {
  const b = new Basket();
  await b.add(k);
  return b.total;
}
```

### `async-returns-promise`

An async function's result type is `Promise<T>`, and only an async function's
is.

```ts reject async-returns-promise
declare function loadNum(k: i64): Promise<i64>;

export async function f(k: i64): i64 {
  const v = await loadNum(k);
  return v;
}
```

```ts fix async-returns-promise
declare function loadNum(k: i64): Promise<i64>;

export async function f(k: i64): Promise<i64> {
  const v = await loadNum(k);
  return v;
}
```

### `promise-all`

`await Promise.all([...])` begins every call in the list, in order, and goes on
when all of them have ended. It gives their values as a tuple, in the order of
the list, whichever call ended first. A list of calls is made with `map`, and
then the values are an array:

```ts
declare function loadUser(id: i64): Promise<string>;
declare function loadCount(id: i64): Promise<i64>;
declare function note(text: string): Promise<void>;

export async function page(id: i64): Promise<string> {
  const [name, count] = await Promise.all([loadUser(id), loadCount(id), note("open")]);
  return `${name}: ${count}`;
}

export async function names(ids: i64[]): Promise<string[]> {
  return await Promise.all(ids.map((id) => loadUser(id)));
}
```

- Each call runs until it first waits, then the next one begins. From there on
  a call goes on when what it waits for is there, so calls of the program's own
  functions take turns at each `await`, in the order that JavaScript gives them.
- When a call fails, the others still run to their end. Then the
  `Promise.all` throws the error of the call that failed first. JavaScript
  throws it at once and leaves the others running with nobody to see how they
  end. A stop, such as an overflow, ends them all at once, as it ends every
  call.
- When an argument throws while the list is being worked out, the calls after
  it do not begin, and those that did are waited for.
- A call that gives nothing has no value to name: leave its place in the
  pattern empty, `const [a, , c] = ...`, or leave it out at the end.
- What stands in the list are calls of `async` functions, of the program or of
  the host, methods and function values too, or another `Promise.all`. In
  `map` stands one call, `(id) => load(id)`, an `async` function, or the name
  of one, `ids.map(load)`. `Array.from(ids, load)` is the same, and
  `Array.from({ length: 4 }, worker)` begins a call for each place. An empty
  list is over at once.
- For each answer the host puts back all that the waiting calls hold, so an
  answer costs more the more calls wait beside it. For thousands of items, go
  through them in parts of a few hundred, one `Promise.all` after another.
- There is no other function of `Promise`. To go on when a call fails, catch the
  error in that call: `async (id) => { try { ... } catch (e) { ... } }`.

```ts reject promise-all
declare function loadNum(k: i64): Promise<i64>;

export async function f(k: i64): Promise<i64> {
  const [a, b] = await Promise.all([loadNum(k), await loadNum(k + 1)]);
  return a + b;
}
```

```ts fix promise-all
declare function loadNum(k: i64): Promise<i64>;

export async function f(k: i64): Promise<i64> {
  const [a, b] = await Promise.all([loadNum(k), loadNum(k + 1)]);
  return a + b;
}
```

### `no-async-callback`

An array method does not wait for its callback, so an async function is not a
callback of one. Begin all the calls and wait for them with
[`Promise.all`](#promise-all), or loop and wait inside the loop, which begins
each call when the one before it has ended.

```ts reject no-async-callback
declare function loadNum(k: i64): Promise<i64>;

async function load(k: i64): Promise<i64> {
  const v = await loadNum(k);
  return v;
}

export async function f(k: i64): Promise<i64> {
  const ks = [k, k + 1, k + 2];
  const vs = ks.map(load);
  return vs.length;
}
```

```ts fix no-async-callback
declare function loadNum(k: i64): Promise<i64>;

async function load(k: i64): Promise<i64> {
  const v = await loadNum(k);
  return v;
}

export async function f(k: i64): Promise<i64> {
  const ks = [k, k + 1, k + 2];
  const vs = await Promise.all(ks.map(load));
  return vs.reduce((sum, v) => sum + v, 0);
}
```

### `no-for-await`

```ts reject no-for-await
declare function loadNum(k: i64): Promise<i64>;

export async function f(k: i64): Promise<i64> {
  const ks = [k, k + 1, k + 2];
  let sum = 0;
  for await (const x of ks) {
    sum += x;
  }
  return sum;
}
```

```ts fix no-for-await
declare function loadNum(k: i64): Promise<i64>;

export async function f(k: i64): Promise<i64> {
  const ks = [k, k + 1, k + 2];
  let sum = 0;
  for (const x of ks) {
    const v = await loadNum(x);
    sum += v;
  }
  return sum;
}
```

## Example

```ts example
declare class Item {
  price(): i64;
  stock(): i64;
}

declare function loadItem(id: i64): Promise<Item>;

type Pick = { kind: "ok"; total: i64 } | { kind: "err"; code: i64 };

class Basket {
  private total: i64 = 0;
  count: i64 = 0;

  async add(id: i64, qty: i64): Promise<Pick> {
    const it = await loadItem(id);
    const stock = it.stock();
    const price = it.price();
    drop(it);
    if (stock < qty) {
      return { kind: "err", code: 1 };
    }
    this.total += price * qty;
    this.count += qty;
    return { kind: "ok", total: this.total };
  }
}

export async function buy(a: i64, b: i64): Promise<i64> {
  const bk = new Basket();
  const r = await bk.add(a, 2);
  if (r.kind === "err") {
    return -r.code;
  }
  const r2 = await bk.add(b, 1);
  switch (r2.kind) {
    case "ok":
      return r2.total;
    case "err":
      return -r2.code;
  }
}
```
