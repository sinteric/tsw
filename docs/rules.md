# App language rules (short)

A strict subset of TypeScript, compiled to wasm. Anything not listed here is rejected.

## Types
- Numbers: `i64` (integer; money is i64 in 1/10000 units) and `f64`. `boolean`. `string` literals only.
- Integer division: `idiv(a, b)`. `%` works on i64.
- Arrays: `i64[]`, `T[]`. `a.push(x)`, `a.length`, `a[i]` gives `T | null`, so write `a[i] ?? 0`. `a[i] += x` is allowed.
- Object types: `type P = { x: i64; y: i64 }`, made with `{ x: 1, y: 2 }`.
- `null` only (no `undefined`). `T | null`, narrowed by `if (x !== null)`, or `x ?? default`.
- Every variable needs an initial value. `let` or `const`. Write the type when the literal does not say it: `let n: i64 = 0`.
- No closures, no arrow functions, no generics, no exceptions (`throw`, `try` are rejected), no module-level variables.

## Result unions (how errors are handled)
- An operation that can fail returns a union tagged by `kind`:
  `type Res = { kind: "ok"; value: i64 } | { kind: "err"; code: i64 }`
- You must look at `kind` before reading other fields: `switch (r.kind) { case "ok": ...; case "err": ... }`
  (every kind must have a case, each case ends with `break`, `return` or `continue`),
  or `if (r.kind === "err") { return r; }` and then `r` is the `ok` kind below it.
- A call whose result can be an error cannot be ignored as a statement: store it and check it.
- Bugs (impossible states) use `assert(cond)`, which stops the program. There is no catch.

## Classes
- `class Name { field: T = init; private f: T; readonly g: T; constructor(...) { this.f = ...; } method(...): T { ... } }`
- Every field must get a value: an initializer or `this.f = ...` directly in the constructor body.
- Make objects with `new Name(...)`. Call methods as `x.m(...)`. A method cannot be taken as a value.
- No `extends`, `implements`, `abstract`, `static`, getters/setters, `#private`, generic classes, `export class`.
- Export functions, not classes.

## Host resources and async
- The host gives resources: `declare class Account { balance(): i64; owner(): i64; }` (methods only).
- Plain host functions: `declare function now(): i64;`
- Async host functions: `declare function loadAccount(id: i64): Promise<Account>;` The result type of a host
  Promise is `i64`, `f64`, `boolean` or a resource.
- Your own functions and methods can be `async` and return `Promise<T>` (any type).
- `await` must be the whole value of a statement, and only on a direct call:
  `const a = await loadAccount(id);`, `x = await f();`, `await f();`, `return await f();`.
  Not `1 + await f()`, not `this.x = await f()`, and a Promise cannot be stored, passed or `.then`-ed.
- Awaits can be inside `if`, `for`, `while` and `switch`.

## Example
```ts
declare class Item { price(): i64; stock(): i64; }
declare function loadItem(id: i64): Promise<Item>;

type Pick = { kind: "ok"; total: i64 } | { kind: "err"; code: i64 };

class Basket {
  private total: i64 = 0;
  count: i64 = 0;

  async add(id: i64, qty: i64): Promise<Pick> {
    const it = await loadItem(id);
    if (it.stock() < qty) {
      return { kind: "err", code: 1 };
    }
    this.total += it.price() * qty;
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

Check a file with: `/tmp/bench3-ai check FILE.ts` (prints `ok` or the first error with line:column).
