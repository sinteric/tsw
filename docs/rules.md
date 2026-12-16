# App language rules

The app language is a strict subset of TypeScript, compiled straight to wasm.
Anything not listed here is rejected. Each rule below has an id, a short
reason, a program the compiler rejects and the fixed program it accepts. The
rule tests in `crates/harness/tests/rules.rs` compile every example in this
file: each `reject` block must fail with the message kept in
`tests/rules/<id>.txt`, and each `fix` and `example` block must compile and
give the same results as Node.

## Types

- Numbers are `i64` (integer; money is `i64` in 1/10000 units) and `f64`.
  `number` is `f64`, as in TypeScript. `boolean`. `string`, see
  [Strings](#strings).
- A number literal takes the type of its place: `let x: number = 0` and
  `x * 2` make `0` and `2` f64. With no place to say, `const k = 2` is
  `i64`, and `1.5` is always `f64`.
- `+ - *` on `i64` stop the program on overflow. `%` is for `i64` only.
- Arrays: `T[]`. `a.push(x)`, `a.length`, `a[i]` gives `T | null`, so write
  `a[i] ?? 0`. `a[i] = x` and `a[i] += x` stop the program when `i` is out
  of range.
- Object types: `type P = { x: i64; y: i64 }`, made with `{ x: 1, y: 2 }`.
- `null` only, no `undefined`. `T | null` is narrowed by `if (x !== null)` or
  read with `x ?? fallback`.
- Every variable starts with a value: `let n: i64 = 0`.

### `int-division`

`/` is for `f64`. Integer division is spelled out, so that rounding is
always visible.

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

### `f64-remainder`

`%` is for `i64` only.

```ts reject f64-remainder
export function frac(x: f64): f64 {
  return x % 1.0;
}
```

```ts fix f64-remainder
export function frac(x: f64): f64 {
  return x - toF64(toI64(x));
}
```

### `no-mixed-numbers`

`i64` and `f64` never mix by themselves. Convert with `toF64` and `toI64`.

```ts reject no-mixed-numbers
export function scale(n: i64, x: f64): f64 {
  return n * x;
}
```

```ts fix no-mixed-numbers
export function scale(n: i64, x: f64): f64 {
  return toF64(n) * x;
}
```

## Strings

- A `string` is text that does not change. Build one with a template,
  `` `Count: ${n}` ``, or join two strings with `+`; `s += t` adds to a
  string variable or field.
- A template takes `string`, `i64`, `f64` and `boolean` values. An `f64`
  prints as JavaScript prints it: `0.1`, `1e+21`, `NaN`, `-Infinity`.
- `a === b` and `a !== b` compare the text. `s.length` counts UTF-16 units,
  as JavaScript does, so `"😀".length` is 2.
- Strings have no order yet: `<` and `>` are rejected.

```ts example
export function label(n: i64, x: f64, on: boolean): string {
  let s = `Count: ${n}, rate ${x / 4.0}, ${on}`;
  s += "!";
  return s;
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

A template prints `string`, `i64`, `f64` and `boolean` values. Print the
fields of an object one by one.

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

A template does not print `null`. Say what to print instead with `??`.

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

### `literal-takes-its-place`

A number without a type is `i64`. Give it the type where it is declared,
so that it can meet an `f64`.

```ts reject literal-takes-its-place
export function price(x: number): number {
  const rate = 2;
  return x * rate;
}
```

```ts fix literal-takes-its-place
export function price(x: number): number {
  const rate: number = 2;
  return x * rate;
}
```

### `no-undefined`

Only `null` stands for "no value".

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
  return xs[0] ?? 0;
}
```

### `index-is-nullable`

`a[i]` can be past the end, so it is `T | null`.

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

### `no-module-variables`

Only a call's return value and its host writes survive the call, so there are
no variables outside functions.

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

## Functions inside functions

A function made inside another function stays in the call it is made in,
unless it goes to the host (see [Functions the host keeps](#functions-the-host-keeps)).
Pass it straight to an array method, or name it with `const` and call it:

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
- A function can read and change the variables around it, and `return` leaves
  the function, not the loop.
- A top-level function's name works too: `xs.map(double)`.

### `local-function-stays`

A local function is called, passed to an array method or handed to the host.
It is not a value that a variable can hold.

```ts reject local-function-stays
export function pick(n: i64): i64 {
  const double = (x: i64): i64 => x * 2;
  const g = double;
  return g(n);
}
```

```ts fix local-function-stays
export function pick(n: i64): i64 {
  const double = (x: i64): i64 => x * 2;
  return double(n);
}
```

### `local-function-types`

A local function named with `const` has types on its parameters, because
nothing around it says what they are.

```ts reject local-function-types
export function twice(n: i64): i64 {
  const f = x => x * 2;
  return f(n);
}
```

```ts fix local-function-types
export function twice(n: i64): i64 {
  const f = (x: i64): i64 => x * 2;
  return f(n);
}
```

### `local-function-const`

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

A local function does not call itself. Make it a top-level function.

```ts reject no-recursive-local
export function fact(n: i64): i64 {
  const f = (k: i64): i64 => (k <= 1 ? 1 : k * f(k - 1));
  return f(n);
}
```

```ts fix no-recursive-local
function f(k: i64): i64 {
  return k <= 1 ? 1 : k * f(k - 1);
}

export function fact(n: i64): i64 {
  return f(n);
}
```

### `reduce-start`

`reduce` always starts from a value, so an empty array has an answer.

```ts reject reduce-start
export function sum(n: i64): i64 {
  const xs: i64[] = [n, n + 1];
  return xs.reduce((a, b) => a + b);
}
```

```ts fix reduce-start
export function sum(n: i64): i64 {
  const xs: i64[] = [n, n + 1];
  return xs.reduce((a, b) => a + b, 0);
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

## Functions the host keeps

A declared host function can take a function, such as a click handler or a
painter:

```ts
declare function button(label: string, onClick: () => void): void;

button("Add", () => add(item));
```

- Pass an arrow, a local function or a top-level function's name. The
  parameter types come from the declaration, so `(x) => ...` needs no type.
- The host may run the function while the call is still running, as a painter
  inside `view()` is, or keep it and run it later, as a click handler is.
- The function keeps a copy of each value it uses from around it, as the value
  is when the call ends. Every later run starts from those copies.
- It uses only `const` variables and parameters from around it: not `let`
  variables, `this`, resources or local functions. It does not change what it
  uses.
- A function type is written only on a parameter of a declared host function.
  Its parameters are `i64`, `f64`, `boolean` or resources, and it returns one
  of those, `string` or `void`.
- An `async` function does not hand functions to the host itself. If a
  function it calls hands one over and an `await` then waits, the program
  stops, because the list of handed functions does not survive the wait: hand
  them over after the last `await`, or from a call without `await`.

For the host: a function arrives as an `i32` handle into the module's `__fns`
list. The export `[fn]<host function>.<parameter>` runs one:
`(fns, handle, ...arguments)`. During the call, `fns` is the `__fns` global.
To keep the functions after the call, pack `__fns` with `__pack` and keep the
block; to run one later, restore the block with `__blob` and `__unpack` and
pass the pointer `__unpack` returns as `fns`. A handle of the wrong type, or
out of range, stops the program.

```ts example
declare function later(f: () => i64): void;
declare function paintNow(f: (x: i64) => i64): i64;

function bonus(x: i64): i64 {
  return x + 1;
}

export function view(n: i64): i64 {
  const base = n * 10;
  later(() => bonus(base));
  return paintNow((x) => x + base);
}
```

### `function-type-for-host`

A function type is only written on a parameter of a declared host function.
Inside the program, call a local function or pass it to an array method.

```ts reject function-type-for-host
function apply(f: (x: i64) => i64, x: i64): i64 {
  return f(x);
}

export function run(n: i64): i64 {
  return apply((x) => x * 2, n);
}
```

```ts fix function-type-for-host
export function run(n: i64): i64 {
  const f = (x: i64): i64 => x * 2;
  return f(n);
}
```

### `capture-const`

A function the host keeps sees its copies, never later changes to a `let`
variable, so it only uses `const` variables and parameters. Copy the value
into a `const` first.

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

A function the host keeps changes only its copy of what it uses, and the copy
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

### `no-capture-this`

A function the host keeps does not use `this`. Copy the fields it needs into
`const` variables.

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

### `no-capture-resource`

A resource belongs to the call it is used in, so a function the host keeps
does not use one. Keep the key and ask the host again.

```ts reject no-capture-resource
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

```ts fix no-capture-resource
declare class Item {
  price(): i64;
}
declare function getItem(k: i64): Item;
declare function later(f: () => i64): void;

export function arm(k: i64): i64 {
  later(() => getItem(k).price());
  return 0;
}
```

### `no-handler-in-async`

An `async` function does not hand functions to the host yet. Hand them over
from a function without `await`.

```ts reject no-handler-in-async
declare function later(f: () => i64): void;
declare function loadNum(k: i64): Promise<i64>;

export async function arm(k: i64): Promise<i64> {
  const n = await loadNum(k);
  later(() => n);
  return n;
}
```

```ts fix no-handler-in-async
declare function later(f: () => i64): void;
declare function loadNum(k: i64): Promise<i64>;

function keep(n: i64): void {
  later(() => n);
}

export async function arm(k: i64): Promise<i64> {
  const n = await loadNum(k);
  keep(n);
  return n;
}
```

### `no-labels`

Loops use plain `break` and `continue`. Labels are rejected.

```ts reject no-labels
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

```ts fix no-labels
function hit(i: i64, n: i64): boolean {
  for (let j = 0; j < n; j++) {
    if (i * j === 6) {
      return true;
    }
  }
  return false;
}

export function find(n: i64): i64 {
  for (let i = 0; i < n; i++) {
    if (hit(i, n)) {
      return i;
    }
  }
  return 0;
}
```

## Result unions

- An operation that can fail returns a union tagged by `kind`:
  `type Res = { kind: "ok"; value: i64 } | { kind: "err"; code: i64 }`.
- Look at `kind` before reading other fields: a `switch` with a case for
  every kind, each ending in `break`, `return` or `continue`, or
  `if (r.kind === "err") { return ...; }`, after which `r` is the other kind.
- A call whose result can be an error is stored and checked, never dropped.
- Bugs (impossible states) use `assert(cond)`, which stops the program. There
  is no `throw` and no `catch`.

### `no-throw`

Errors are values. `throw` is rejected.

```ts reject no-throw
export function check(n: i64): i64 {
  if (n < 0) {
    throw 1;
  }
  return n;
}
```

```ts fix no-throw
type Checked = { kind: "ok"; value: i64 } | { kind: "err"; code: i64 };

function check(n: i64): Checked {
  if (n < 0) {
    return { kind: "err", code: 1 };
  }
  return { kind: "ok", value: n };
}

export function run(n: i64): i64 {
  const r = check(n);
  if (r.kind === "err") {
    return -r.code;
  }
  return r.value;
}
```

### `no-try`

There is no `try`. A bug that should stop the program is an `assert`.

```ts reject no-try
export function safe(n: i64): i64 {
  try {
    return idiv(10, n);
  } catch (e) {
    return 0;
  }
}
```

```ts fix no-try
export function safe(n: i64): i64 {
  if (n === 0) {
    return 0;
  }
  return idiv(10, n);
}
```

### `check-kind-first`

Fields other than `kind` are read only after `kind` is known.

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

A `switch` on `kind` has a case for every kind.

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

### `known-kind`

A `kind` that the union does not have is a typo.

```ts reject known-kind
type R = { kind: "ok"; v: i64 } | { kind: "err"; code: i64 };

function get(n: i64): R {
  if (n > 0) {
    return { kind: "ok", v: n };
  }
  return { kind: "err", code: 2 };
}

export function failed(n: i64): boolean {
  const r = get(n);
  return r.kind === "error";
}
```

```ts fix known-kind
type R = { kind: "ok"; v: i64 } | { kind: "err"; code: i64 };

function get(n: i64): R {
  if (n > 0) {
    return { kind: "ok", v: n };
  }
  return { kind: "err", code: 2 };
}

export function failed(n: i64): boolean {
  const r = get(n);
  return r.kind === "err";
}
```

### `kind-is-not-a-value`

`kind` is only compared or switched on, never stored.

```ts reject kind-is-not-a-value
type R = { kind: "ok"; v: i64 } | { kind: "err"; code: i64 };

function get(n: i64): R {
  if (n > 0) {
    return { kind: "ok", v: n };
  }
  return { kind: "err", code: 2 };
}

export function failed(n: i64): boolean {
  const r = get(n);
  const k = r.kind;
  return k === "err";
}
```

```ts fix kind-is-not-a-value
type R = { kind: "ok"; v: i64 } | { kind: "err"; code: i64 };

function get(n: i64): R {
  if (n > 0) {
    return { kind: "ok", v: n };
  }
  return { kind: "err", code: 2 };
}

export function failed(n: i64): boolean {
  const r = get(n);
  return r.kind === "err";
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

## Classes

- `class Name { field: T = init; private f: T; readonly g: T; constructor(...) { this.f = ...; } method(...): T { ... } }`
- Every field gets a value: an initializer, or `this.f = ...` directly in the
  constructor body.
- Objects are made with `new Name(...)`, and methods are called as
  `x.m(...)`.
- Functions are exported, classes are not.
- A class can take type parameters, `class Stack<T> { ... }`; see
  [Generics](#generics).

### `no-extends`

Classes do not inherit. Share code through a field or a function.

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

### `no-implements`

There are no interfaces for classes to implement.

```ts reject no-implements
interface Sized {
  size(): i64;
}

class Box implements Sized {
  size(): i64 {
    return 1;
  }
}

export function f(): i64 {
  return new Box().size();
}
```

```ts fix no-implements
class Box {
  size(): i64 {
    return 1;
  }
}

export function f(): i64 {
  return new Box().size();
}
```

### `no-abstract`

```ts reject no-abstract
abstract class Shape {
  n: i64 = 0;
}

export function f(): i64 {
  return 0;
}
```

```ts fix no-abstract
class Shape {
  n: i64 = 0;
}

export function f(): i64 {
  return new Shape().n;
}
```

### `no-static`

A static member would be a module variable. Use a function.

```ts reject no-static
class Counter {
  static start: i64 = 0;
}

export function f(): i64 {
  return 0;
}
```

```ts fix no-static
function start(): i64 {
  return 0;
}

export function f(): i64 {
  return start();
}
```

### `no-accessors`

Getters and setters hide work behind a field read. Write a method.

```ts reject no-accessors
class Box {
  w: i64 = 2;

  get area(): i64 {
    return this.w * this.w;
  }
}

export function f(): i64 {
  return 0;
}
```

```ts fix no-accessors
class Box {
  w: i64 = 2;

  area(): i64 {
    return this.w * this.w;
  }
}

export function f(): i64 {
  return new Box().area();
}
```

### `no-hash-private`

Write `private`, not `#`.

```ts reject no-hash-private
class Box {
  #n: i64 = 0;
}

export function f(): i64 {
  return 0;
}
```

```ts fix no-hash-private
class Box {
  private n: i64 = 0;

  get(): i64 {
    return this.n;
  }
}

export function f(): i64 {
  return new Box().get();
}
```

### `no-function-fields`

A field holds data, not a function.

```ts reject no-function-fields
class Box {
  cb: () => i64 = () => 1;
}

export function f(): i64 {
  return 0;
}
```

```ts fix no-function-fields
class Box {
  cb(): i64 {
    return 1;
  }
}

export function f(): i64 {
  return new Box().cb();
}
```

### `no-export-class`

Export a function that uses the class.

```ts reject no-export-class
export class Box {
  n: i64 = 0;
}

export function f(): i64 {
  return 0;
}
```

```ts fix no-export-class
class Box {
  n: i64 = 0;
}

export function f(): i64 {
  return new Box().n;
}
```

### `no-detached-method`

A method is called, never taken as a value.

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

- Object types, interfaces, classes and top-level functions take type
  parameters: `type Box<T> = { v: T }`, `interface Page<T> { items: T[] }`,
  `class Stack<T> { ... }`, `function first<T>(xs: T[]): T | null`. A
  plain alias works too, `type List<T> = T[]`, and so does a result union,
  `type Outcome<T> = { kind: "ok"; value: T } | { kind: "err"; msg: string }`.
- Type arguments are any type: `i64`, `f64`, `boolean`, `string`, object
  types, classes, arrays, `T | null`, resources, and other generic types,
  `Box<Box<i64>>`, `Pair<i64, string>[]`. A generic type can hold itself
  through an array or `| null`, `type Tree<T> = { v: T; kids: Tree<T>[] }`.
- A generic type is always written with its type arguments, `Box<i64>`.
- A call writes the type arguments, `first<i64>(xs)`, or leaves them to the
  arguments, `first(xs)`. They come from the arguments alone: not from the
  type the result is given to, and not from an arrow function's body. `new`
  works the same way, `new Stack<i64>()` or `new Node(x, null)`.
- Each use with its own type arguments is compiled as if it were written out
  by hand: `Box<i64>` and `Box<string>` are two object types, and
  `first<i64>` and `first<string>` are two functions. Nothing is boxed and
  no type is looked up while the program runs.
- The body of a generic function or class is checked once for each set of
  type arguments it is used with, so an operation on a `T` value has to
  work for every type it is used with. When one does not, the error names
  the use and where it is, `in \`total<string>\` called at 12:3: ...`. A
  generic function, class or type that is never used is not checked.
- `T | null` where `T` is already `X | null` is `X | null`.

### `no-type-constraints`

There are no constraints on type parameters: the body is checked for each
type it is used with instead.

```ts reject no-type-constraints
type Named = { name: string };

function nameOf<T extends Named>(x: T): string {
  return x.name;
}

export function f(): i64 {
  return nameOf({ name: "ab" }).length;
}
```

```ts fix no-type-constraints
type Named = { name: string };

function nameOf<T>(x: T): string {
  return x.name;
}

export function f(): i64 {
  const n: Named = { name: "ab" };
  return nameOf(n).length;
}
```

### `no-default-type-arguments`

```ts reject no-default-type-arguments
type Box<T = i64> = { v: T };

export function f(): i64 {
  const b: Box<i64> = { v: 2 };
  return b.v;
}
```

```ts fix no-default-type-arguments
type Box<T> = { v: T };

export function f(): i64 {
  const b: Box<i64> = { v: 2 };
  return b.v;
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

A type parameter that no argument tells is written at the call.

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

### `checked-per-use`

`total<string>` makes the body add strings to an `i64`, so that use is the
error.

```ts reject checked-per-use
function total<T>(xs: T[]): i64 {
  let t = 0;
  for (let i = 0; i < xs.length; i++) {
    t += xs[i] ?? 0;
  }
  return t;
}

export function f(): i64 {
  return total(["a", "b"]);
}
```

```ts fix checked-per-use
function total<T>(xs: T[]): i64 {
  let t = 0;
  for (let i = 0; i < xs.length; i++) {
    t += xs[i] ?? 0;
  }
  return t;
}

export function f(): i64 {
  return total([1, 2]);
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

A method takes the type parameters of its class, not its own.

```ts reject no-generic-methods
class Shelf {
  n: i64 = 0;

  put<T>(x: T): i64 {
    this.n += 1;
    return this.n;
  }
}

export function f(): i64 {
  return new Shelf().put("a");
}
```

```ts fix no-generic-methods
class Shelf<T> {
  n: i64 = 0;

  put(x: T): i64 {
    this.n += 1;
    return this.n;
  }
}

export function f(): i64 {
  return new Shelf<string>().put("a");
}
```

### `no-generic-arrow`

```ts reject no-generic-arrow
export function f(): i64 {
  const same = <T>(x: T): T => x;
  return same(1);
}
```

```ts fix no-generic-arrow
function same<T>(x: T): T {
  return x;
}

export function f(): i64 {
  return same(1);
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

- The host gives resources, `declare class Item { price(): i64; }` (methods
  only), plain functions, `declare function getNum(k: i64): i64;`, and async
  functions, `declare function loadItem(id: i64): Promise<Item>;`. The result
  of a host Promise is `i64`, `f64`, `boolean` or a resource.
- A resource is given back with `drop(x)` once it is no longer needed.
- Your own functions and methods can be `async` and return `Promise<T>`.
- `await` is the whole value of a statement, on a direct call:
  `const a = await loadItem(id);`, `x = await f();`, `await f();`,
  `return await f();`. A Promise is never stored, passed or `.then`-ed.
- Awaits can be inside `if`, `for`, `while` and `switch`.
- A resource and a host function can take type parameters,
  `declare class Signal<T> { get(): T; set(v: T): void; }` and
  `declare function signal<T>(v: T): Signal<T>;`. The host has no generics,
  so each use with its own type arguments is its own set of imports, named
  with the type arguments written as in error messages: `Signal<i64>` imports
  `[method]Signal<i64>.get`, `[method]Signal<i64>.set` and
  `[resource-drop]Signal<i64>`, and `signal<i64>` imports `signal<i64>`.
  Nested types are spelled the same way, `signal<Box<string>[]>`, and
  several type arguments are separated by `, `. The host provides each set
  the program uses.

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

### `host-results-are-scalars`

A host Promise gives a number, a boolean or a resource.

```ts reject host-results-are-scalars
type S = { a: i64 };

declare function load(): Promise<S>;

export function f(): i64 {
  return 0;
}
```

```ts fix host-results-are-scalars
declare function loadNum(k: i64): Promise<i64>;

export async function f(k: i64): Promise<i64> {
  const a = await loadNum(k);
  return a;
}
```

### `await-alone`

`await` is the whole value of a statement.

```ts reject await-alone
declare function loadNum(k: i64): Promise<i64>;

export async function f(k: i64): Promise<i64> {
  const x = 1 + (await loadNum(k));
  return x;
}
```

```ts fix await-alone
declare function loadNum(k: i64): Promise<i64>;

export async function f(k: i64): Promise<i64> {
  const a = await loadNum(k);
  return 1 + a;
}
```

### `await-in-async`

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

### `await-into-locals`

An awaited value goes into a local, then into a field.

```ts reject await-into-locals
declare function loadNum(k: i64): Promise<i64>;

class Box {
  n: i64 = 0;
}

export async function f(k: i64): Promise<i64> {
  const b = new Box();
  b.n = await loadNum(k);
  return b.n;
}
```

```ts fix await-into-locals
declare function loadNum(k: i64): Promise<i64>;

class Box {
  n: i64 = 0;
}

export async function f(k: i64): Promise<i64> {
  const b = new Box();
  const v = await loadNum(k);
  b.n = v;
  return b.n;
}
```

### `no-async-arrow`

```ts reject no-async-arrow
export function f(): i64 {
  const g = async () => 1;
  return 0;
}
```

```ts fix no-async-arrow
async function g(): Promise<i64> {
  return 1;
}

export async function f(): Promise<i64> {
  const n = await g();
  return n;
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
