# tsw — start here

tsw is a type-safe, stable language that compiles to WebAssembly as reliably
and as fast as possible, and that AI and people use well. It is written as
TypeScript, because TypeScript fits that goal; being in TypeScript is not by
itself a reason for something to be in tsw. It is made for embedding.

`tsw::compile(src)` returns the module or the errors, the first one with its
line and column. `tsw::compile_files(entry, &read)` compiles a program in
several files: `read` gives a file's text by its path, the compiler follows
the imports from `entry`, and each error also names its file.
A `CompileError` is the first error; its `more` holds the others in the order
of the text, up to 100 in all, and `all()` goes through every one. Text that
does not parse gives one error, and errors in declarations come before those in
function bodies, which are checked once the declarations are right.

The module's memory may grow to the 4 GiB a WebAssembly memory holds. The
host sets each app's limit with the engine's store limits,
`StoreLimitsBuilder::memory_size` in wasmtime and in wasmi, and a program that
needs more stops with a trap of kind `TrapKind::Memory`, with no source
place.

When a program stops with a trap, the host can say where in the source. The
module exports a mutable i32 global `__site` (`tsw::SITE_GLOBAL`), set before
every call and every point that can stop, and ends with a custom section
`tsw.sites` that maps each site to its file, line, column and kind (integer
overflow, division by zero, shift count, number conversion, assertion, stopped
inside a call, budget used up, memory used up, an error that nothing caught, a place or a
count that is not a whole number, a value for the host nested too deep, a
function for the host that uses variables which change). A site's value is its place
in the table, counting from 1, times 16, plus 1 plus the kind's code, so the
low four bits name the kind even in a module without the section, and a stop
with no source place, like memory used up, has place 0 and its kind.
`tsw::site_kind(site)` reads the kind, and `tsw::site_number(i, kind)` gives
the value of the table's site `i`. After a trap the host reads `__site` and
passes it to `tsw::trap_site(&wasm, site)`; `Output::sites` holds the same
table. The exported `__reset` sets `__site` back to 0, so a call that stops
reports a site of its own, and 0 names no kind.
`tsw::strip_sites` returns the module without the section. This works on
wasmi and wasmtime alike, since it needs no trap offset from the engine.

A program throws and catches errors (`throw`, `try`, `catch`, `finally`)
inside the wasm: a thrown error stays in a global, a function that may throw
returns, and its caller tests the global and jumps to its `catch` or
`finally` or returns too. No engine feature for exceptions is needed, and a
function that cannot throw has no test. An error that nothing catches stops
the call with a trap, and the exported i32 global `__thrown`
(`tsw::THROWN_GLOBAL`), 0 otherwise, then holds an address, where
`tsw::thrown(&memory, address)` reads the error's name, message, site, depth
and own address. A `[call]<type>` export does not trap: it returns with
`__thrown` set, so an error in a callback goes on through the host function
that ran it. A host function refuses a call by making an error with the
exported `__new_error` (`tsw::NEW_ERROR`) and passing it to `__throw`
(`tsw::THROW`) before it returns; `__throw(0)` clears an error. A call of a
host function therefore always counts as one that may throw. A stop is never
caught by the program.

A function of the host may say that it never returns, `declare function
refuse(words: string): never;` (`Wit::Never`, only as a result). In `tsw-host`
its closure gives a `Result<Infallible, Error>`, so it can only fail, and
`GuestFn<A, Infallible>` is a function of the program that always throws. One
registered from data that returns all the same is an `Error::Type`, and under
another host the program stops there.

`Output::texts` lists the texts written straight into the calls of host
functions and resource methods, for a host that wants its texts to come from
somewhere else: tsw itself refuses none. Each `tsw::TextAt` has the place, the
`call` as the interface names it (`app.button`, `[method]Doc.rename`), the
`param`, the `path` of fields when the text stands in an object written there
(a list adds nothing to it), and the `parts`: one for a literal, and for a
template the pieces around its values. Each side of a `?:`, `??`, `||`, `&&` and
`+` counts, and one of a string union too, which the interface tells apart. A
text with nothing of its own (`""`, `${n}`) and one that comes through a
variable or another function are not in it. `Module::texts` holds those of each
file.

Each module also carries its `Output::interface` in a custom section
`tsw.interface` (format `tsw::INTERFACE_FORMAT`), which `tsw::strip_sites`
keeps. `tsw::read_interface(&wasm)` reads it back, `None` when the section
is missing, cut short, nested past the WIT depth limit, longer than its
contents or in another format, and `tsw::write_interface(&wasm, &iface)`
returns the module with the section replaced.
An `Interface` has one `tsw::Item` for each import and export: its `name`, its
`func` (a `tsw::FuncType`: each parameter as a `tsw::Field`, its name, its type
and whether it may be left out, `limit?: i64`; the result a Promise gives or a
call returns; and `is_async`), and for an export `hosts`,
the names of the imports that a call of it can reach. `Interface::types` holds
the program's named records, tagged unions and string unions that cross, as
`WorldType`s, a generic one once with its type parameters, each after the
types it uses (a union written in place has no name and is not among them), and `Interface::ts_type(&wit)` writes a type with those names.
A parameter written as a pattern takes the first of `a`, `b`, .. that no other
one has. `hosts` counts what is called directly, through functions, methods,
constructors and callbacks, by a function value the export makes, even one it
gives to the host to run later, and `drop`. For a function that comes in from
the host it has the `[call-host]<type>` import and what every function of that
type in the program reaches, since the host may hand one of those back. What
a host function does by itself is not in it. Each
`[call]<type>` export is an item too; `<name>$resume`, `<name>$result` and the
`[result]<name>` import, the parts of an async function, are not.

The host can also get the calls that led to a trap. `tsw::compile_with(src,
&Options { call_stack: true, .. })`, and `tsw::compile_files_with`, keep a
ring of the last 256 call sites in memory: each call writes its site at slot
`__depth % 256` of the ring at `__stack` and adds one to `__depth` (both
exported globals, `tsw::DEPTH_GLOBAL` and `tsw::STACK_GLOBAL`), and takes the
one off when it returns. After a trap the host reads both and passes them,
with the memory and the depth it set before its call, to
`tsw::call_stack(&wasm, &memory, stack, from, depth)`, which gives the sites
innermost first. A trap leaves `__depth` high; the exported `__reset` sets it
back to zero. Without the option the module is byte for byte the one
`tsw::compile` gives, with no ring and no globals. `Options::world` is the
world that `compile_for` takes.

A program compiled against a world (`compile_for`, `compile_files_for`, or
`Options::world`) sees the world's types, resources and imports as if they
came before its text, and declares none of them itself: a declaration the
world already has is an error whose fix drops it, and a host function or
resource the world lacks is an error too. Error lines, columns and fixes, trap
sites and float literal offsets count from the program's own text; an error
inside the world's declarations has line 0 and no file.
A world with `open_exports` (`export *;` in WIT text, `Host::open_exports()`)
lets the program export functions the world does not name, with the types the
program gives them; the exports it does name must still be there and fit.
`World::declarations()` writes the world as text: types, `declare class`
resources, `declare function` imports (`declare namespace` blocks for
namespaces), then one `export declare function` line for each export the host
calls, and `export * from "app";` last when the exports are open. A record or
list that goes to the host, as an argument, a function's result or an export's
result, is written `Readonly<Row>` or `readonly T[]`, since the host only
reads it; `from_declarations` takes both forms there and refuses `readonly`
on what comes from the host.
`World::from_declarations(&text)` reads that text back, with the line
in each error, so `World::from_declarations(&w.declarations())?.declarations()`
is the same text.

The host can stop a call that runs too long, the same way on every engine. The
module exports a mutable i64 global `__budget` (`tsw::BUDGET_GLOBAL`). Each
time round a `while`, `for` or `for ... of` loop, each time an array method
or `Array.from` calls the function it was given, and on entry to a function that can
be called again before it returns, directly, through other functions or
through a host function that calls back into the program, the code checks it:
at 0 the call stops with a trap of kind `TrapKind::Budget` at that loop,
method or function, and otherwise it takes one off. Other loops inside the
runtime spend nothing.
The host sets the budget before each call and can read what is left after it;
it starts at -1, which never reaches 0, so a host that never sets it gets no
limit. The stop point depends only on the program, its input and the budget,
so wasmi, wasmtime and a browser stop at the same place. An `await` ends the
call, so the budget covers the work between two awaits.

In a program with `Promise.all` one call waits on several answers of the host,
and the module says which one it means with a number. It exports a mutable i64
global `__answer` (`tsw::ANSWER_GLOBAL`), and only such a module has it. The
host reads it first thing in an async import: 0 for a wait outside a
`Promise.all`, and otherwise the number that this answer goes by. When the
answer is there, the host sets `__answer` to its number after `__reset` and
calls `<name>$resume`. In the `[result]<name>` import it reads `__answer` again
and gives the answer of that number. An async import that has its answer at once
does the same, and one that refuses at once in such a module says that it is
ready and throws in its `[result]` import.

- **The language** → [`docs/rules.md`](docs/rules.md). Every rule has a
  program the compiler rejects and the fixed program it accepts, and the rule
  tests compile both.
- **TypeScript** → `crates/tsw/lib/tsw.d.ts` declares tsw's own library: the
  number types, `decimal`, and the methods of strings, arrays and `Math`. A
  program that tsw accepts also passes `tsc --strict` with that file in place
  of JavaScript's library, so a type or method added to the compiler is added
  there too. `crates/harness/tests/tsc.rs` holds this, and its lists name the
  programs that `tsc` still refuses.
- **The code**:
  - `crates/tsw`: the compiler, behind its `compile` feature, on by default.
    `compiler.rs` runs its steps: oxc parses the text; `check/` reads every
    declaration first, then checks each body and gives a typed program
    (`ir.rs`: functions, statements and expressions, each with its type, every
    conversion and copy written out); `write/` turns that program into wasm
    with wasm-encoder; its one error is a program too big for wasm memory. `check/flow.rs`
    follows what each place is known to hold along the paths through a body,
    by type and by literal value (`known.rs`), as `tsc` does, a place in a local
    variable or in a module constant (`Root`), and which variables declared
    without a value have one (`filled`); a loop whose body does not check with
    what was known before it is checked once more without what was known of the
    variables it sets (`check/loops.rs`); `check/cond.rs`
    reads conditions, `||`, `&&` and what each side of a test says, and
    `check/unclear.rs` refuses one that would take a `0` or empty text as
    missing, and `check/number_tests.rs` a `Number.isNaN` or `Number.isInteger`
    of a number that may be missing; every
    refusal is a `fail` or `fail_fix` with its rule's id. A value that may be
    missing (`?.`, `?:`) has a type of its own there, `Nil::Missing` beside
    `Nil::Null` (`types.rs`), because `tsc` calls it `undefined`; in the wasm and
    at the host both are the same nothing. `check/optional.rs` follows a `?.`
    chain, whose cuts are `Kind::Safe` in the IR. `check/rest.rs` checks a
    call's arguments and gathers those of a `...rest` parameter into a list.
    `check/any_count.rs` passes a function where a type has `...rest`
    (`FnSig::rest`): one that names more than the type gets its own defaults for
    what is not given, and one without a default for it is refused.
    `check/tries.rs` checks `throw` and `try`, and joins what is known on
    every way into a `catch`, a `finally` and the code after it;
    `check/inherit.rs` checks classes that extend `Error`, and gives the names
    `RangeError`, `TypeError` and `URIError` to the classes of `lib/errors.ts`, which the
    dates and `decodeURIComponent` throw too. `check/guards.rs` checks functions whose result is
    `x is T`: a `return` that may be wrong is checked while the program runs
    (`Kind::Sure`), and a value that a guard said no to is checked where it is
    read (`Flow::told`). It also finds what `filter` and `find` keep from the
    test they are given, `Boolean` among them.
    A program in several files becomes one text first: `files/scan.rs` reads
    what a file declares, imports and exports again, `files/links.rs` finds
    each name through the files (`Links`) and checks it, and `files/mod.rs` puts
    the texts one after another. In the parsed text every top-level name of a
    file, and every use of one in a file that imports it, under another name or
    as `m.f` too, is then spelled as its own name with its file's number at the
    end (`files/seal.rs`), as `Spelling` says and `lower/names.rs` does it, so
    the checker and the writer see two names where two files use one. What
    leaves the compiler has the plain name (`files::unsealed`): exports, the
    interface and the imports. An error shows each such name as its own file
    writes it, `Row`, `Mine`, `m.Row`, or `Row (in a.ts)` when the file sees
    another `Row` (`Links::shown`), and a place inside a message counts from
    its own file (`Check::at`).
    `lower/indexed.rs` makes an `interface` that has only an index signature a
    type alias of it, and `lower/lists.rs` writes `Array<T>` as `T[]`.
    `lower/` changes the parsed text of a class before the names in it are
    looked up, for a program that has a `#` or a `static`: `lower/privates.rs`
    makes `#name` a private member named `#name`, and `lower/statics.rs` moves
    each static member after its class as a function or a constant named
    `Box.make`. `lower/walks.rs` gives a class's
    `*[Symbol.iterator]()` that text as its plain name, and
    `check/generators.rs` calls it where a loop, a spread or a list made from
    values goes over the object (`own_walk`). `lower/methods.rs` makes a method written in an object literal
    an arrow function, for every program. `lower/properties.rs` makes a
    constructor's parameter with `readonly`, `private` or `public` a field of the
    class and a statement that sets it. `check/field_types.rs` finds the type of
    a field that writes none from the value it starts with. A field that holds an
    arrow is a function value made in the constructor, which holds the object
    (`find_this` in `check/values.rs`); one without a written result is in
    `Types::untyped_arrows` until its body is checked. A getter or a setter is a method named `get area` or
    `set area`, which `check/accessors.rs` calls where the name is read or set.
    A method that an object type asks for is a field of type `Ty::Method`, a
    function value in an object made by a literal and nothing in a class
    instance. `check/through.rs` makes one function for each such method that a
    program calls: it asks the object which class made it and calls that class's
    method, and otherwise the value in the field, so a call of it is a plain
    call for the rest of the compiler. The same file checks `implements`.
    A member of a union whose tag has several literals, `kind: "add" | "sub"`,
    is one member for the types and one struct for each literal in
    `UnionDef::variants` (`check/split.rs`, `StructDef::part_of`), which the
    kinds, the host and JSON use. A union without a tag is told apart by the
    fields its members have, `UnionDef::told`: `apart.rs`, which the host's side
    uses too, and `telling.rs` find those fields,
    `check/has_field.rs` checks `"and" in x`, which asks the type of the block
    in the wasm, and `check/objlit.rs` finds the member of a literal. An object
    may have more fields than its type, so once the program is checked
    `telling::Flows` follows every object from the type it was made with through
    each place that takes it (`Kind::Fit`, spreads and patterns), refuses one
    with the fields of two members, and gives the types that may come as each
    member (`Checked::comes`), which `write/mixes.rs` tests for.
    `check/by_kind.rs` reads a field that all
    members have and store differently, as a `Kind::Keyed` on the tag, a text or
    a boolean. `check/destructure.rs` checks patterns: an array pattern over
    anything but a list first makes a list of as many values as it names
    (`Check::source_list`).
    `check/words.rs` writes a value as text, an object with the method
    `toString(): string` by a call of it, and `check/flats.rs` checks what the
    function of `flatMap` gives, a list or one value (`Flat`), in each part of a
    conditional by itself. `lower/taken.rs` writes a function of the language that
    is used as a value, `xs.map(Math.round)`, as an arrow that calls it.
    `check/spreads.rs` checks a spread that gives its fields only sometimes,
    `...(note && { note })`. `Check::this_type` is the class that `this` names
    as a type.
    A tuple is a struct whose `Shape` is `Tuple`, with fields `0`, `1`, ..;
    `check/tuples.rs` checks its literals and indexes, and `check/tuple_lists.rs`
    reads one as a list: `tuple_as_list` makes a list of its values, and for a
    loop or a callback `Kind::Listed` says how one value is read from the tuple
    by its place, so that a change made in the loop is seen and no list is made.
    It also makes a tuple of a new list for `as` (`list_as_tuple`). `check/keyed.rs` checks
    `p[key]` on an object, whose key names one of its fields: it reads each
    field that the key may name (`Kind::Keyed`), or sets one of a type that
    they share (`Place::Keyed`), and `write/keyed.rs` writes the choice. `Ty::Open` stands only
    in an expected type, for the part that a generic call has yet to find
    (`[K, V][]` for the list given to `find`), so that a list is read as
    tuples there.
    A part of the language's library is written in tsw, in `crates/tsw/lib/*.ts`:
    `library.rs` adds the parts a program's words may use after its text (it
    reads the text without its comments, which `limits.rs` finds),
    under names that start with `tsw$` (`tsw$Array$pop<T>(xs: T[])` is the
    method `pop` of a list, `tsw$Array$from$map` one form of `Array.from`), so
    a program's lines and sites do not move, and a function that nothing calls
    is not written. `check/library.rs` checks a call of one and the calls that
    only the library makes (`tsw$at`, `tsw$resize`, `tsw$copy`, which read and
    move elements without a check, and `tsw$find`, `tsw$cut`, `tsw$code` and
    others, which work on a string by the place of its bytes: `Lib::Bytes`,
    `write/strings.rs`). `check/strings.rs` picks the method of a string and
    refuses the ones that `slice` and a plain `$` replace,
    `lib/address.ts` holds `encodeURIComponent` and `decodeURIComponent`,
    `check/powers.rs` checks `**` and the functions of `lib/math.ts`, which
    are the methods of `libm` written in tsw (`THIRD_PARTY_NOTICES.md`),
    `check/formats.rs` the ways to write a number as text
    (`lib/number.ts`), and `check/statics.rs` holds the constants and functions of `Math`, `Number`
    and `String`. `Map` and `Set` are `lib/collections.ts`: a table that keeps
    its keys in the order they came, looked through one by one up to eight
    keys and by a hash of the key after that, and that a walk follows when it
    is packed, so a program may change what it walks. A type of theirs is a
    struct whose `StructDef::own` says which it is and with what arguments;
    `check/collections.rs` checks `new Map(..)`, their members, what a key may
    be and a walk of one, `write/keys.rs` writes the hash of a key and the
    test of two (`Lib::Hash`, `Lib::Same`), and `hash.rs` has the hash in
    Rust too, for `write/tables.rs`, which lays out a constant one as data.
    Objects, lists and functions are compared by place (`Types::by_place`): one
    object has one address, a constant one too (`Out::things`), and none of its
    types changes that. A function value has no single address, since each use of
    its name makes a block, so `write/origins.rs` finds where it comes from
    (`F_ORIGIN`, in a module that compares one): a top-level function by a number,
    a block that only passes on by the function in it (`Stands::Wraps`), and a
    function made inside another one, whose name is used as a value more than once
    (`Sharing::values`), by an empty object that its line makes and each of its
    blocks holds (`Stands::Marked`). A `Map` or a `Set` with such keys marks them
    by address, so a copy of its table that a compaction makes is `stale`
    (`StructDef::table`, `struct_case` in `write/module.rs`), as a constant one is
    at first, and the first look in it works the marks out again
    (`tsw$rehash`); it does not cross to the host.
    `Record`, `Partial` of one and the functions of `Object` are
    `lib/records.ts`: one whose keys are strings or a text type is a `Map` inside,
    and one whose keys are a string union or a union of whole numbers is a list
    with a value for each member, found by the member's place (`Lib::Rank`), beside the order its
    literal named them in. `check/records.rs` checks their types, literals,
    reads, changes and `delete`, and `write/tables.rs` lays out constant ones.
    `check/said.rs` finds the texts written straight into a call of the host
    (`Output::texts`). `check/given.rs` checks `console` and the host functions
    that the language itself asks for (`given`): each is an ordinary import,
    `console.log(text: string)`, which a host registers with
    `namespace("console").func("log", f)`, and a world that lacks one that the
    program needs is an error at the call.
    `Temporal` is `lib/calendar.ts` (dates, times, durations, their texts and
    rounding), `lib/moments.ts` (instants and time zones) and
    `lib/temporal.ts` (the functions and methods a program calls);
    `check/temporal.rs` checks its types, functions, fields and mistakes, and
    `given.rs` the host functions `Temporal.now`, `timeZone`, `zoneName`,
    `offset` and `transition`, so a module holds no time zones. A program
    that names one of the types gets that type's text form too.
    A regular expression is read when the program compiles: `regex/tree.rs`
    turns what oxc parsed into a tree of characters, repeats and groups, with
    a clear error and a fix for what does not read or is left out, and
    `regex/graph.rs` and `regex/emit.rs` write each one as a wasm function of
    its own that goes over whole characters and marks the places it has tried once a
    search gets long, so its time stays in step with the text; only a
    back-reference can take longer, and then it spends budget.
    `check/regex.rs` checks `RegExp`, `RegExpExecArray` and the methods of
    strings that take a pattern, and knows which groups of a written pattern
    always hold text; `check/recall.rs` finds a pattern with `g` that is
    passed to a function which tests with it; `lib/regex.ts` has the walks,
    `replace` and `split` over what a search found.
    `parseRegExp` is `lib/patterns.ts`: it reads a pattern from text into a
    tree, writes that as rows of five numbers and searches by them, so a
    `RegExp` holds either the number of a written pattern or such rows
    (`tsw$foundAny`). The letters' other cases and the sets of `\p{...}` that
    it needs are the text `regex/characters.txt`; a unit test in
    `regex/table.rs` says how that text is made from `regex-syntax` and
    `regex/names.txt`, and `TSW_BLESS=1 cargo test -p tsw --lib` writes it
    again.
    `parseJson` and `JSON.stringify` are `lib/json.ts`: the parts that read and
    write one text, number, list, `Record` or date; `check/json.rs` writes, for
    each object type, tuple, string union and tagged union that a program reads
    or writes, a function of its own out of them, so a module holds only what
    its types need, and refuses a type that has no form in JSON. The place and
    the line in an error are worked out only when a text does not fit.
    `parseF64` is `lib/float.ts`, which JSON uses too: it gives the number
    nearest to the text, from whole numbers of any length where a plain
    division is not exact.
    `toUtf8`, `parseUtf8`, `toBase64` and `parseBase64` are `lib/bytes.ts`, over
    a `u8[]`, the one type for bytes; `check/bytes.rs` refuses JavaScript's own
    names for bytes (`TextEncoder`, `Uint8Array`, `btoa`, ..) with a fix to these.
    `localeCompare` is `lib/order.ts`: it goes over both texts once for each of
    the three levels, character by character and without a list, and only
    where marks stand out of order or join a letter past another mark it splits
    both and puts them in order first. Its table, `order/weights.bin`, is
    Unicode's default order (CLDR 48, Unicode 17), read with `tsw$word` and
    `tsw$half` (`write/order.rs`) and put into a module that calls it, once.
    `crates/harness/src/order/` makes the table from the data of the crates
    `icu_collator` and `icu_normalizer`, pinned for this, and
    `cargo run -p harness --bin order` writes it again. Chinese characters go
    by their numbers, as the published order says; Node's go by radical and
    stroke.
    `forEach` of one is `Kind::Walk`, written in place (`write/each.rs`). `chars.rs` writes the wasm that takes one character out of a
    string and makes one from its number. In the wasm a library function has no
    sites of its own: a stop in it is at the call of it, and it spends budget
    only when it calls a function of the program. `check/targs.rs` works out
    type arguments: from the receiver, then the plain arguments, then the
    place the result goes to, then what an arrow returns, then the parameter's
    default and at last its constraint. `check/holes.rs` goes over an argument
    written as a list or an object that holds `[]` or `null` beside the
    parameter's type, so that its other parts tell the type arguments
    (`Check::type_only` keeps the types of such a first look and undoes the rest).
    A list or an object written as an argument is tried with the type that the
    place asks for (`Check::placed_literal`), once for all the calls inside each
    other (`Check::asking`). `check/params.rs` holds a generic's
    parameters (`Params`) with what each one `extends` and its default, and
    refuses a type argument that does not keep a constraint; one asked for while
    the declarations are still being read waits in `asks`. A generic body is
    compiled for each set of type arguments (`check/generic.rs`). Beside that a
    second `Check`, with `rigid` set, checks each generic of the program once
    for every type, with `Ty::Param` where its parameters stand, and keeps only
    the errors: `check/rigid.rs` says what such a value can do, and `rigid.rs`
    holds what is known of each (`ParamDef`), a parameter itself or a type made
    from one, `keyof T`, `T[K]`, `Partial<T>`, `NonNullable<T>` or the part of
    a `T` that a test asked for or left (`Found`). A method's own parameters
    stand before those of its class in its `Params`, whose `around` holds the
    types of the class's. `check/generic_local.rs` checks a generic function
    inside another: one that uses nothing around it is compiled as a function
    of the program, one that does is made in place for each set of type
    arguments, as a value when it is async or calls itself. In an instance a test that always gives the same is
    no error, and what is behind it is not written. `check/adapt.rs`
    passes a function where more arguments are given than it takes, or values of
    a narrower type, `string` where it takes `string | i64`, a whole number where
    it takes a `number`. `write/throws.rs`
    finds the functions that may throw,
    through calls and function values, and `write/errors.rs` writes the test
    after each call of one, and the jumps through `finally`.
    `check/operators.rs` reads `keyof T`, `T["name"]`, `T[number]` and `typeof
    x` in a type, `check/reshape.rs` makes the types of `Partial`, `Required`,
    `Pick`, `Omit`, `Exclude`, `Extract` and `NonNullable` and puts a union of
    literals together, and `check/left_out.rs` refuses the parts of TypeScript
    that tsw leaves out and says what to write, and `check/elsewhere.rs` says it for
    the names that a browser or Node has and a program has not. A union of numbers,
    `1 | 2 | 3`, is `Ty::Nums` (`types.rs`), the type of a place only: a value
    read from it is a plain number with the numbers it may be as its `known`,
    so it calculates as one.
    A text type, `` `${number}-${number}` ``, is `Ty::Forms` (`textform.rs`), the
    type of a place only as well: a value read from it is a string with
    `Value::Form` in its `known`. `TextForms::has` cuts a text in any way that
    fits, as the regular expression that `regex/forms.rs` writes into the module
    does; `formfits.rs` says what the compiler takes, by the first cut as `tsc`
    does, and what a test may tell apart. `check/text_types.rs` makes such a type
    and the form of a template, and `check/plain_texts.rs` finds the templates of
    a generic call that `tsc` reads as plain strings.
    A union of kinds, `string | number`, is `Ty::Mix` (`mixes.rs`), a list of
    its types with one of each `Sort`; `| null` stays outside it. A value of one
    is the address of a box whose type says which kind it holds, and an object
    or a list in one is boxed as well. `check/parts.rs` puts a value into one
    and refuses what needs one kind first, `check/typeofs.rs` checks `typeof`
    and `Array.isArray`, `check/made.rs` `instanceof` over kinds, classes, maps,
    dates and the host's classes, and `write/mixes.rs` writes the boxes and the
    tests. `kinds_met` makes one where a conditional, `??`, a list or two ways
    through the code give different kinds.
    `unknown` is `Ty::Unknown`: `null` or such a box, over the kinds that a test
    finds again, which `mixes::unfolded` lists, so most rules see it as that
    `Ty::Mix`. `Ty::Made` in it is an object known only by its block's type.
    A list of one type in it, `readonly string[]`, is told by a guard or by `as`:
    its elements are boxes there, so `check/told_lists.rs` makes a list of them
    with a function of `lib/unknown.ts` wherever the value goes on, and reads a
    length, a place and `===` from the list that was there (`as_it_was`). A
    function that captures such a name captures that list (`Var::told`).
    `check/unknown.rs` says what goes in, what comes out and what to write
    instead, and `check/forms.rs` writes its text and its JSON last, over the
    kinds that the finished program puts into an `unknown` anywhere.
    `x as T` is a plain conversion when `T` takes every `x`, and otherwise
    `Kind::Cast`, which stops the program for a value that is no `T`:
    `casts.rs` says which types may meet, `check/casts.rs` checks `as` and
    `satisfies`, and `write/casts.rs` writes the test and works it out for a
    module constant.
    `check/named.rs` names the types that cross and `write/reach.rs` finds
    the host functions each export can reach, both for the interface.
        `crossed.rs` walks every type that crosses. A union of kinds is a
    `Wit::Union(Kinds)`, its kinds in the order of their `Class` and objects of one in the order of
    their field names (`kinds.rs`), and a type
    that holds itself a `Wit::Tree` (`trees.rs`): a table of the types on the way back to
    itself, each naming the others with `Wit::Node`, put into one form so
    that the same type written in two ways is equal. `check/crossing.rs` refuses what
    does not cross, `write/across.rs` writes one function each way for every such type of a
    tree, which counts how deep it is and stops at `MAX_DEEP` (128) with
    `TrapKind::Deep`, and `write/shape.rs` holds the layouts. For a map, a set, a record and a
    date among them, `check/wires.rs` makes the library functions that take one
    apart and put it together again (`tsw$Map$_out`, `tsw$Map$_in`, which gives
    `null` for a value that is none), and `write/wires.rs` writes what those give
    in the layout of the host.
    `write/crossing.rs` lists the function types that cross, one for each
    shape the host sees. An array's `Seal` (`types.rs`) says whether it can
    change, is held readonly by tsw alone or is written `readonly`, which
    `tsc` counts too; `fits.rs` says which type goes where.
    `check/lends.rs` lets a readonly value go to a parameter that is not written
    readonly when the function only reads it: its body is checked once more with
    that parameter readonly, as a job of its own (`Reader`) for a function of the
    program and at once (`check/read_here.rs`) for one inside a function, and the
    call still goes to the function as it was written. `check/reading.rs` says in
    which ways a body is tried (`Way`): as it is written, and with the types that
    the lent value reaches read as readonly wherever the body writes them, so that
    a list of its own may collect them; `Gives` is what the call then gives.
    `write::reach::drop_unused` leaves out what only the second check made.
    `check/widen.rs`
    makes a number that nobody gave a type a `number` when one is put into
    it: it follows a variable, a list or an object back to the numbers it
    started with, marks them, and the body is checked again from the start,
    or the whole program when they are in a module constant.
    `leaves.rs` finds where each function value goes (`Sharing`): it stays in its
    call, leaves it, or goes to the host. The checker makes a value of it in one
    of the ways of `ir::Way`: one that stays shares the variables around it, one
    that the host gets copies them, and one that leaves is first tried with
    copies and, when it uses something that changes, made with shared variables
    (`Way::Changes`). The host must never hold such a one, since every later run
    shares the held values: `Shape::Value::changes` marks it, its block's second
    word is then negative (`mark_of` in `write/values.rs`), and so is that of a
    function that captured one, `pass_out` stops the program where one goes to
    the host, and `__hold` looks through what a function reaches
    (`functions_first` in `runtime.rs`). A module without such a function has
    none of this. A `for` whose variable such a function uses makes a new one
    each round (`Check::renew`).
    `check/nested.rs` says where a function inside a function is made: a
    `function` before the statement that first uses it, both forms after what
    they use is declared. Those that call each other in a circle, which
    `circles.rs` finds, are made together: each is first a shared variable
    without a value (`Var::pending`), which the others capture.
    `check/there.rs` knows what the text reads as always there, an element of a
    list or a variable that starts from one, and gives the error of such a value
    where it may be `null` the fix `!`.
    `check/chosen.rs` says what to write for `a && f();`, `a ? f() : g();` and an
    object that is made and left.
    `check/labels.rs` checks labels and every `break` and `continue`: one with a
    label is `StmtKind::Leave`, which leaves a `StmtKind::Part`, the whole of the
    labelled statement or one round of its loop.
    `Promise.all` is `Wait::All`: `check/together.rs` checks the list or the
    `map` or `Array.from` of calls and makes each one a `Kind::Begin`, which starts an async
    function and gives its frame as a `tsw$Call`; `lib/together.ts` holds the
    calls of a group, the answers asked for and the queue of the calls that go
    on next, in the order in which JavaScript runs them, and
    `write/together.rs` starts, wakes and reads a frame. The outermost group
    runs the queue until it is empty and then waits for the host. Every async
    frame of such a program starts with the fields of a `tsw$Call`; a program
    without `Promise.all` has none of this. A function that only passes a call
    on (`Check::passes`) takes no turn in the queue. `lower/together.rs`
    makes `(x) => load(x)` in the `map` or the `Array.from` an async arrow and puts a `Promise.all`
    inside another one into an async function of its own.
    An arrow that only passes an async call on, `() => load(1)`, is a
    `Code::Passed` where an async function is wanted (`check/infer.rs`).
    `check/assign.rs` checks every change of a place. `Gives` says whether a
    larger expression asks for its value, the new one of `(x = 1)` and `++x` or
    the old one of `x++`; the parts of the place then go into locals first, and
    the whole is a `Kind::After`, statements to run and then a value. One that
    stands right after another, `a = b = 1`, is in `Sharing::chained` and needs no
    parentheses of its own. `Change::sure` is the `!` of `xs[0]! += 1`.
    `check/written.rs` finds the value that a name or `ROWS.a` was written as, so
    that rows of constants with whole numbers in one and fractions in another get
    one type. `check/listed.rs` writes `Object.keys`, `values` and `entries` of a
    module constant as a list of its fields, which it takes from the text of the
    constant (`Check::constant_value`).
    `match_loops.rs` finds the loops over the matches of a pattern with `g` that
    `tsw fix` writes with `matchAll`. `check/echoes.rs` drops an error about a
    value that may be `null` where an earlier test of it has an error of its own.
    An `await` is `Kind::Await` in what the checker gives, wherever it stands.
    `waits.rs` then takes each async function apart, so that every wait is a
    statement of its own (`StmtKind::Wait`): what was worked out before one goes
    into a local first, in the order of the text, and a `?:`, `&&`, `??` or `?.`
    around one becomes an `if`. `write/asyncs.rs` saves those locals with the
    others in the function's frame.
    A generator is a function that gives a `Kind::Generator` and a second one,
    of `Shape::Steps`, that holds its body: `check/generators.rs` splits them
    and checks `yield`, which waits as an `await` does (`Wait::Yield`), and
    `lower/yields.rs` makes `yield* xs` a loop. Its value is the
    `tsw$Generator` of `lib/collections.ts`, whose block is also the frame of
    the body, and `write/steps.rs` writes `tsw$resume`, which goes on in the
    body that the block names. A loop over one ends it on every way out
    (`StmtKind::Close`).
    `write/grow.rs` finds the string variables that a loop or a callback adds to,
    `out += x`, and keeps beside each one the address of the block that it alone
    holds. An addition then writes behind the text while the block has room, and
    otherwise makes one twice as long (`append` in `strops.rs`). A read that may
    keep the text ends that first and gives back the room (`Out::settle`); one
    that only looks at it, a length, a comparison or a search, does not
    (`Out::look_at`).
    `write/fixed.rs`
    evaluates module constants (`folds.rs` does the arithmetic) and lays them
    out in the data section. A constant that it cannot evaluate, one set by a
    call, is run while the program compiles: `check/computed.rs` checks its value
    as the body of a function without parameters, and so is a number or a text
    that is more than a literal, which every use then reads by name.
    `write/trial.rs` writes a trial module that holds only what those constants
    need, runs it with wasmi, one constant after another in the order of the
    text, and tells what throws, stops, takes too long or asks the
    host; `write/ran.rs` reads each value back out of the trial's memory by its
    type, and `write/still.rs` finds what in it would change later and is refused.
    The values then go into the data section as written ones do, and the
    functions that only they called are not in the module.
    `Texts` (`files/mod.rs`) has what the errors of these runs need, since they
    come after the check.
    `typenames.rs`
    puts a type's name together and takes it apart (`Cell<[i64, i64][]>`), for
    the compiler, a world and `tsw-host` alike. Without the feature the
    crate keeps only what a module's reader needs, with no parser: `Wit`,
    `Interface`, `World` (WIT text and `.d.ts`), `TrapSite`, `camel` and the
    section readers and writers.
  - `crates/cli`: the `tsw` command (`cargo run -p tsw-cli -- <command>`).
    `tsw check <entry.ts>` compiles a program and reports its errors;
    `tsw build <entry.ts> -o <out.wasm>` writes the module (`--strip-sites`
    drops the trap table and keeps the interface, `--call-stack` keeps the ring of call sites); `tsw fix <entry.ts>` applies the first fix that the errors have and
    compiles again until no error has a fix left, then writes the files
    (`--dry-run` writes nothing); `tsw site <module.wasm> [<site>]` prints the
    source place of a trap site; `tsw dts <file.wit>` prints a
    world's declarations, its exports as `export declare function` lines; `tsw lsp` is a language server on
    stdin and stdout. The server checks the file being edited as the main file
    of its program, reading its imports from the editor or the disk, and
    publishes every error, with its code and its rule's link, on the file
    it is in; a code action at an error applies its fix. Positions are in UTF-16,
    as LSP counts them. `initializationOptions.world` names a WIT file to
    check against; when it does not load, the server says so with
    `window/showMessage` and shows that error on every file it checks. A
    message over 64 MiB ends the server with exit code 2. A WIT type nests at
    most 64 deep. `--world <file.wit>` checks the
    program against a world. With `--json` each command prints one JSON
    object with `ok`. `check`, `build` and `fix` add `errors`, each with
    `code` (the rule id, or null), `message`, `file`, `line` and `col`
    (1-based, columns in bytes), `fix` (`start` and `end` byte offsets in that
    file, `line`, `col`, `text`) and `docs` (the rule's link in
    `docs/rules.md`), and on success `wasm_bytes` and `sites` (a count);
    `build` adds `out`, and `fix` adds `fixed` (each fix applied) and
    `written`. `site` adds `sites`, each with `site`, `kind`, `message`,
    `file`, `line`, `col`, `end_line` and `end_col`. `dts` adds
    `declarations`. A run that ends with exit code 2 prints `ok: false` and
    `failure`, its message. Exit code 0 is success, 1 a compile error, an
    import that is missing included, and 2 a bad command or an unreadable
    entry, module or WIT file.
  - `crates/tsw-host`: runs a compiled module on wasmi or wasmtime behind one
    API (`Engine::Wasmi`, `Engine::Wasmtime`). A `Host<T>` registers host
    functions as typed Rust closures checked against `Output::interface`
    (`func`, `func_async` answering `Answer::Now` or `Answer::Later(ticket)`,
    each by its name in the interface, `app.scale` for a function in
    `declare namespace app`). `namespace("app").func("save_doc", f)` and
    `resource::<R>().method("bump_by", f)` register `app.saveDoc` and
    `[method]R.bumpBy` (snake_case to camelCase, the same mapping as record
    fields, `tsw::camel`; `func` keeps the exact name), `.params(&[..])`
    names the parameters of the function just registered (`a`, `b`, .. by
    default; `"limit?"` for an `Option` that the script may leave out), and `export::<A, R>(name)` and `export_async` declare what the
    host calls. A function whose types are known only at run time, from
    data, is registered with `func_dyn(name, params, result, f)` and
    `func_dyn_async` (and `Space::func_dyn`, `Methods::method_dyn`): its
    parameters are `tsw::Field`s, each with its name and its type (a
    function's signature is its `Wit::Func`), its result an `Option<Wit>`, and `f`
    takes a `Vec<Val>` and gives an `Option<Val>` (async: an
    `Answer<Option<Val>>`); such a registration goes in the same table as a
    typed one. `Vec<Val>` is an `Args` and `Option<Val>` a `Ret` whose types
    are checked when the call runs, so every entry point takes them, `call`,
    `run`, `start`, `complete` and their `_with` and `_in` forms, and
    `Cx::call` and `Cx::run` with a `GuestFn::from(func_ref)` or a `Kept` of
    them; a value count or a `Val` that does not fit the function's types is
    `Error::Type`, before anything is written to the program.
    A record's field that may be left out is an `Option` marked
    `#[tsw(optional)]`, or `Field::optional(name, inner)` in data, and a
    `Val::Record` may leave it out too.
    `name_type(name, wit)` names a record (or an enum, a union), so the world declares
    `type Name = { ... }` and every signature with that record writes its name, since a
    script uses an object type only by its name. A generic record or tagged
    union is named once with `Generic<N>` where its type parameters go
    (`Sides<Generic<0>>`), and `#[derive(Record)]` and `#[derive(Tagged)]` on
    a generic Rust type do that themselves: the world holds it as a
    `tsw::WorldType` with its `type_params` (`World::types`, the body's
    `Wit::Handle("T")` standing for `T`), declares `type Sides<T> = { ... }`
    once and writes each use with its arguments, `Sides<f64>` or
    `Sides<Length>`, by fitting the record to it (a type named without
    parameters wins), and a tagged instance carries its arguments in its
    name, `Maybe<i64>`, as the compiler names it. `WorldType::instance` fills
    in the arguments and `WorldType::fit` finds them. `world()` refuses an
    instance with no generic type of that name, one with another count of
    arguments and a generic type that does not use one of its parameters, and
    `World::from_declarations` refuses the same, a generic type used without
    its arguments and arguments given to a type that takes none. `Res::from(handle)` reaches
    a resource that came in as a `Val::Handle`. `Host::world()` builds the `tsw::World` from those
    registrations: functions, namespaces, resources with their methods
    (every resource a signature names, too), callbacks (`GuestFn`), and the
    records and enums the derives name, so `world.declarations()` (the
    `.d.ts`), `tsw::compile_for(src, &world)` and the linked closures come
    from one source. A generic function or resource is registered once with
    `Generic<N>` (type parameter `T`, `U`, .., holding the value as a `Val`)
    where its type parameters go: `cell` taking `Generic<0>` and giving
    `Res<Cell<Generic<0>>>`, and the methods of `Cell<Generic<0>>`
    (`ts_name::<V>()` names a type the way the compiler does, for
    `Resource::name`). It declares `cell<T>` and `Cell<T>` in the world
    and serves every instance the program imports, `cell<Pt>` and
    `[method]Cell<Pt[]>.get` for a record the script declares too: at link
    the registration is fitted to the import, each type parameter standing
    for one type and a handle's name filled in with the type arguments, and
    while the call runs `Cx::type_args` gives them (`["Pt"]`) and
    `Cx::res_name`, `new_res`, `res` and `take_res` fill them into the
    resource's name, so a handle is checked against `Cell<Pt>`. A value the
    host gives back is checked against the type the program imports. An
    exact registration (`cell<i64>`, `[method]Cell<i64>.get`) wins over
    the generic one, and the world declares only the generic one;
    `world()` refuses, with `Error::World`, an instance with no generic
    registration, a method whose first parameter is not its
    handle, a `params` count that does not fit, a name in brackets, two
    types that share a name, an `export` of `Vec<Val>` or `Option<Val>`, a
    typed function taking a `GuestFn` of them, whose signature it cannot
    write, and a `name_type` of anything but a record, an enum or a union. The `Host<T>` instantiates a `Program<T>`
    from an `Output` (`instantiate`, with the `compile` feature) or from the module's bytes alone (`instantiate_wasm(&wasm, data)`, which reads the interface
    and the trap sites from the module's own sections), which calls exports by name or through a
    checked `Export`, starts async exports and resumes them with
    `complete(ticket, task, value)`, where `Task::waits` lists what the task
    waits for, each a `Waiting` with its `ticket()` and `import()`: one, or
    several with `Promise.all`, answered in any order; a ticket that the task
    does not wait for is `Error::Type`
    (a task resumes even when a resource it waits on was freed meanwhile, and
    a use of that handle after the `await` stops the program; a task the host
    drops never resumes, the one way to cancel a call that waits),
    runs functions the host kept (`Kept`), holds host resources (`Res<R>`) and
    names a trap's source site. `Program::set_budget(Some(n))` gives every
    later call, and every stretch of an async call between two awaits, a
    budget of `n` (written to `__budget` before the call; host functions
    called inside it share it); `budget_left` reads what the last call left,
    `None` when no budget was set, and `set_budget(None)` lifts the limit.
    `Program::call_with(scope, name, args)`, `run_with(scope, &kept, args)`,
    `call_async_with`, `start_with` and `complete_with(scope, ticket, task, value)`
    move a value of the embedder's (`'static`, `Send` or not) into the
    program for that one call or stretch of an async call and give it back
    with the result, `(result, scope)`, also when the call fails; a host
    function reaches it with `Cx::scope::<S>()`. `call_in`, `run_in`,
    `call_async_in`, `start_in` and `complete_in` lend a borrow instead:
    `call_in::<S, _, _>(&mut v, name, args)` with `v: S::Cx<'_>` for a
    marker `S: Scope` (`type Cx<'a>`), which a host function reaches with
    `Cx::lent::<S, _>(|v, cx| ..)`, a closure that gets the value and the
    `Cx` and cannot keep either. While that closure runs, the slot is empty,
    so a host function that the program calls inside it does not reach the
    value unless the closure lends it again with `cx.lend::<S, _>(v, |cx|
    ..)`. Reaching a scope that the call has not been given, of another type
    or none, is a host error. A waiting task keeps no scope: each entry point
    lends its own. The lent value's address lives in the store only while the
    entry point runs, and `crates/tsw-host/src/scope.rs` holds the crate's
    other two `unsafe` items: the line that turns it back into a reference,
    and `Send` for the slot that holds it, so `Program` stays `Send`. CI's
    `miri` job runs that file's unit tests under Miri with strict provenance,
    with stacked and with tree borrows, and
    `crates/tsw-host/tests/lent_scope.rs` on wasmi (whose own code needs
    permissive provenance). Inside a
    host function, `Cx::run(&kept, args)` runs a function the program kept
    in an earlier call, under the same nesting limit as `Cx::call`; one
    kept in the call still running is refused, since its block is held
    only when that call ends. A function the program hands to a host
    function (`GuestFn`) is good only while that call or stretch of an async
    call runs: `Cx::call` and `Cx::keep`, which returns a `Result`, refuse
    one from an earlier call with `Error::Type`, so a host that wants it later
    keeps it with `cx.keep` while the call runs. A function value is a
    `Value` like any other, so it crosses both ways wherever a type can go:
    as a parameter or result of a host function, a resource method or an
    export, and inside records, lists and options. The program's own crosses
    as a `GuestFn<A, R>` (`GuestFn<A, Async<R>>` for one whose type returns a
    Promise); `Program::keep` keeps one that an export gave, since a result
    function is held when its call ends. The host's own is a `HostFn<A, R>`
    (`HostFn::new` from a closure like `func`'s, `HostFn::new_async` from one
    like `func_async`'s), which the program calls like its own; a `Kept`
    crosses back too. `Val::Func(FuncRef)` is the run-time form of either,
    and `FuncRef::from(host_fn)` makes one. Inside, a program's function is
    the address of its block and a host function a handle with `2` in its
    low bits: the host runs the program's through the module's
    `[call]<type>` export and the program the host's through the
    `[call-host]<type>` import, one of each for every function type that
    crosses, and `__hold(ptrs, n)` holds kept functions after their call
    (see docs/rules.md, "Functions and the host").
    Resources live in the program's handle table until the program calls
    `drop(x)` or the host frees them: `Program::take_res` and `Cx::take_res`
    take the value out (`None` when the handle is not a live resource of that
    type), `drop_res` and `Program::drop_handle` free it. A program that uses a
    freed handle, in a method call or a `drop`, stops with a trap at that use.
    tsw-host never frees a resource handle by itself: `Kept::holds` and `Task::holds`
    list the handles a kept function's block or a waiting task holds, as the
    program reported them with `__keep`, and after a compaction
    `Program::unheld` gives, once, the live handles that a block or task the
    host let go of held and that no block or task still holding them reports,
    for the host to free those it does not keep itself. A host function value
    the host gives lives in the same table: tsw-host frees it itself, when
    the call that gave it ends unless a kept function or a waiting task holds
    it, and otherwise at the compaction after the last one that holds it
    is let go, so `Program::unheld` never lists one.
    A host function may call back into the program at most
    `DEFAULT_NESTED` (16) levels deep, or as many as the host sets with
    `Host::max_nested(levels)`; a deeper call stops the program, with or
    without a budget. Each level uses the calling thread's native stack,
    about 18 KiB in a debug build and 5 KiB in release. At the default the
    limit comes before either engine runs out of stack in a debug or a
    release build, within wasmtime's 512 KiB wasm stack. On wasmtime,
    `max_nested` also sets the wasm stack to 32 KiB a level, never below
    512 KiB, so a host that raises the limit runs its calls on a thread with
    at least that much stack; on wasmi the thread's own stack is the only
    bound past the limit. Values are the WIT types of the boundary
    (`Value`, with `#[derive(Record)]`, `#[derive(Enum)]`,
    `#[derive(Tagged)]` and `#[derive(Union)]` from
    `crates/tsw-host-derive`). Every typed value
    reads and writes itself straight from the flat values or guest memory
    through `abi::Reader` and `abi::Writer` (`abi::Params` and
    `abi::ParamsOut` for a call's parameters, flat or spilled), the crate's
    one copy of the layout; `Val`, for a type known only at run time, is one
    more user of it. An async answer is written out when it is given, and
    copied to the program when it asks for it. A tagged union of the language,
    `{ kind: "edge"; edge: Edge } | { kind: "auto" }`, crosses both ways,
    whole or inside records, lists and `| null`, as `Wit::Tagged(name, tag,
    cases)`, each case a kind and its fields: the discriminant is the case's
    place in that list and the fields are laid out as a record; one past the
    last case stops the program where it comes in. `tsw::Tag` names the field
    that tells the cases apart, `Tag::default()` for `kind`,
    `Tag::named("type")` for another, and `Tag::flag("ok")` for one whose
    values are `true` and `false`, whose kinds are then `"true"` and
    `"false"`. `#[derive(Tagged)]` on a Rust
    enum gives it, a case with no fields or with named fields, its kind the
    case's name with a lower first letter (or `#[tsw(name = "..")]`), its fields
    in camelCase; `#[tsw(tag = "type")]` on the enum names the field, and
    `#[tsw(name = true)]` and `#[tsw(name = false)]` on its two cases make it a
    boolean; `Val::Tagged(kind, fields)` is the run-time form, and
    `abi::Reader::tagged` and `abi::Writer::tagged` the layout. Two tagged
    unions fit when their kinds and each case's fields fit, in any order. A union of kinds, `string | i64`, crosses as `Wit::Union` and is a
    Rust enum with `#[derive(Union)]`, whose cases each hold one value, or the plain `Val` of
    the kind it holds. Objects told apart by the fields they have are such a
    union, with one case for each, a type with `#[derive(Record)]`:
    `Value::takes(&Kind)` says whether a case is the one of a kind, for a record
    by its exact field names, and a `Val::Record` that fits no member is an
    `Error::Type`. A type that holds itself crosses as `Wit::Tree`
    and is a Rust type that does so through a `Vec` or a `Box`; the
    derives build its `Wit` with `own_wit` and its names with `own_name`, which
    know the type they are already in (`crates/tsw-host/src/own_wit.rs`), so a hand-written `Value`
    of such a type calls them too, and `Value` types are `'static`. Reading or writing one more than `MAX_DEEP`
    deep is an `Error::Type`; the deepest takes less than 1 MiB of the calling thread's stack in a debug build.
    `world()` refuses a union whose kinds a program cannot tell apart
    and a type that holds itself with no named object type between. A `decimal` crosses exactly, as
    `Wit::Decimal` (two `i64` flat, 16 bytes in memory: the 96-bit whole
    number, then its digits after the point and its sign) and is
    `tsw_host::Decimal`, `rust_decimal`'s type, at the host; a `Places`
    crosses as `Wit::Places`, a count from 0 to 28, `tsw_host::Places` at the
    host. Either one that the program does not make stops the program where
    it comes in, and the host refuses one from the program.
    A union of numbers, `1 | 2 | 3`, crosses as `Wit::Choice(Choices)` and is a
    plain `i64` or `f64` at the host, `Val::S64` or `Val::F64`;
    `Choices::base()` gives the number's type and `Choices::values()` what it
    may be. A host function or an export typed with the plain number links with
    it, and the host refuses a number that is not among them, both ways; one
    that comes in all the same stops the program. `name_type` names one for a
    world.
    A text type, `` `${number}-${number}` ``, crosses as `Wit::Form(TextForms)` and
    is a `String` at the host, `Val::String`; `TextForms::forms` and
    `TextForm::parts` tell what it may be, and all that holds of a union of
    numbers above holds of it.
    A tuple crosses as `Wit::Tuple` and is a Rust tuple of up to 8 parts, a
    `Map` as `Wit::Map(MapKind, key, value)` and is an `IndexMap` or a
    `BTreeMap`, a `Record` the same with a `Dict` around it, a `Partial` of one
    with a `PartialDict`, a `Set` as `Wit::Set` and is an `IndexSet` or a
    `BTreeSet`, and a date as `Wit::Date(DateKind)` and is the type of the crate
    `jiff` (`tsw_host::jiff` and `tsw_host::indexmap` are the versions it uses).
    `Val` has a form of each. `HashMap` is left out, since its order is another
    one in every run. `crates/tsw-host/src/collections.rs` and
    `crates/tsw-host/src/dates.rs` hold them. `world()` refuses a key that is not
    a number, a boolean, a string or an enum, or one of those or `null`, and a
    `Record`'s key that is not a string, an enum, a text type or a union of whole numbers. A key twice, a `Record`
    without one of its named keys and a date that is none stop the program where
    they come in, and the host refuses them from the program; a date or a
    duration past what `jiff` holds is an `Error::Type`. The compiler writes `tsw::ABI_VERSION` into each
    module (custom section `tsw.abi`, read by `tsw::abi_version`), and
    `tsw-host` refuses a module without that version, and at instantiation
    it checks every import and export of the module against the types its
    `tsw.interface` section gives them, and the section's types against each
    host function's registered types (`Error::Link` when they differ, or when
    the section cannot be read), so a string and a list, or two records of
    the same layout with other fields, do not link. Exports, kept
    functions, async tasks and resource handles belong to the program that
    made them; another program refuses them. A host function that panics
    ends the call with `Error::Host`, on both engines, and so does a host
    function that returns an error. Its `HostError` keeps the `error` for the
    host to downcast, the `site` of the call in the program's source and, with
    `call_stack`, the `stack` that led to it; when the function was called
    inside another one's callback, they are those of the innermost. An error
    that the program throws and nothing catches is `Error::Thrown`, with its
    `name`, its `message`, the `site` of its `throw` and, with `call_stack`,
    the `stack`. A host function throws in the program by returning one,
    `Err(Thrown::new(message).into())`, or `Thrown::named(name, message)` for
    a name other than `Error`; `Program::refuse(ticket, task, thrown)`, with
    `refuse_with` and `refuse_in`, does so at the `await` of a waiting task.
    `Cx::call` and `Cx::run` give an error of the function they ran as
    `Error::Thrown` too: returned from the host function in the same call it
    is the same object in the program again, class and fields kept, and
    returned later it is a new `Error` with its name and message. A program
    that stops is `Error::Trap`, whose `Trap::stop` names
    why, the same on both engines and with or without the sites section:
    `Stop::Budget`, `Stop::Memory` (past the host's memory limit),
    `Stop::Stack` (the engine's stack ran out), `Stop::Nested` (past
    the host's nesting limit), `Stop::Freed` (a freed handle), `Stop::Guest(kind)` (a
    check in the program, by `TrapKind`) and `Stop::Engine` (any other engine
    trap). `Trap::message` is `Stop::message()`, the same text on both
    engines, but for `Freed`, which names the resource and handle, `Nested`,
    which names the limit, and `Engine`, which keeps the engine's text. A trap also has its site and,
    when the module was compiled with `call_stack`, the call stack
    (`Trap::stack`, innermost first); the
    `__reset` it runs before each call also sets `__depth` back to zero. On
    wasmtime, a call
    whose arguments match the export's types as read from the module goes
    through `Func::call_unchecked`, an `unsafe` block.
    `tsw_host::abi` is the canonical ABI the crate lifts and lowers with
    (`load`, `store`, `to_flat`, `from_flat`, `lower_params`, `lift_params`,
    `give_result`, `take_result`, `flat`, `size_align`), over any guest
    memory that implements `abi::Memory` (its bytes and `cabi_realloc`).
    A `Vec<u8>` crosses in one copy (`Reader::bytes`, `Writer::bytes`).
  - `crates/harness`: the test harness. It prints a program as JavaScript,
    with the type of each expression whose type is a number other than
    `i64` from the compiler's `Output::numbers` (each a `tsw::NumberAt`:
    the expression's start and end and its WIT type), and with a conversion
    at each whole number that becomes a `number` by itself, from
    `Output::turned` (each a `tsw::TurnAt`: the expression's start and end, and
    its `Turn`, a whole number that becomes a `number`, a value of several kinds
    whose whole number does, the names of the fields when a spread copies whole
    numbers into `number` fields, a `number` used as a place or a count, which
    stops unless it is whole, or a function that takes or gives a `number` where
    whole numbers are given),
    runs it in Node next to the wasm in wasmtime, and compares results. It
    also generates random well-typed programs. `harness::canon` is wasmtime
    glue over `tsw_host::abi`, so the harness checks the ABI code that hosts
    run; the comparison with Node is the oracle that is independent of it.
  - `crates/bench`: timings of the samples against the same logic in native
    Rust (`cargo run --release -p bench`), of kept list-row functions from
    `crates/bench/apps/todos.ts`, packed against held
    (`cargo run --release -p bench --bin lists`), and of sorting rows from
    `crates/bench/apps/sorting.ts` with `sort` and by hand
    (`cargo run --release -p bench --bin sorting`), and of rows crossing to
    and from the host as records and lists, from `crates/bench/apps/records.ts`
    (`cargo run --release -p bench --bin records`), of writing amounts as
    text from `crates/bench/apps/money.ts`, decimal `toString`, `toFixed` and
    `places` with `toFixed` next to f64 `toFixed`
    (`cargo run --release -p bench --bin money`), of powers, logarithms,
    trigonometry and numbers written as text against Rust, from
    `crates/bench/apps/math.ts` (`cargo run --release -p bench --bin math`),
    of calls through
    `tsw-host` against the same calls made straight on the engine, from
    `crates/bench/apps/host.ts` (`cargo run --release -p bench --bin host`),
    of filtering titles made in
    wasm with a host `toLowerCase`, an own one and none, against native Rust,
    from `crates/bench/apps/case.ts` (`cargo run --release -p bench --bin case`),
    of strings crossing to and from the host, from
    `crates/bench/apps/strings.ts` (`cargo run --release -p bench --bin strings`),
    and of length, comparison, search and slices on one long string, from
    `crates/bench/apps/text.ts` (`cargo run --release -p bench --bin text`),
    and of calls that may throw, `try`, `finally` and a throw that is caught
    next to calls that cannot, from `crates/bench/apps/errors.ts`
    (`cargo run --release -p bench --bin errors`), and of `Map` and `Set`
    with number, text and constant keys and of `Record`s against Rust's
    `HashMap`, from
    `crates/bench/apps/maps.ts` (`cargo run --release -p bench --bin maps`),
    and of dates, their texts and a day added in a time zone against the crate
    `jiff`, from `crates/bench/apps/dates.ts`
    (`cargo run --release -p bench --bin dates`),
    and of regular expressions against the crate `regex`, from
    `crates/bench/apps/regex.ts` (`cargo run --release -p bench --bin regex`),
    and of rows and numbers read from JSON and written as JSON against the crate
    `serde_json`, from `crates/bench/apps/json.ts`
    (`cargo run --release -p bench --bin json`),
    and of base64, UTF-8 and a `u8[]` crossing to and from the host against the
    crate `base64` and `std`, from `crates/bench/apps/bytes.ts`
    (`cargo run --release -p bench --bin bytes`),
    and of maps, sets, dates, unions of kinds and trees crossing to and from the
    host against lists, texts and tagged unions, from `crates/bench/apps/crossing.ts`
    (`cargo run --release -p bench --bin crossing`),
    and of calls that wait for the host one after another against
    `Promise.all`, answered at once and later, from
    `crates/bench/apps/together.ts`
    (`cargo run --release -p bench --bin together`),
    and of sorting names with `localeCompare` and by number against the crate
    `icu_collator` and Rust's own order, from `crates/bench/apps/names.ts`
    (`cargo run --release -p bench --bin names`),
    each on wasmi and wasmtime.
    `cargo run --release -p bench --bin compile` times the compiler itself on
    the samples, the corpus and the bench apps, and on programs of 100, 1,000
    and 5,000 functions.
  - `crates/web-probe`: the compiler built for `wasm32-unknown-unknown`, as a
    browser build would use it. Its export `compile_all` compiles the samples
    and a program in two files and returns how many compiled. Its export
    `host_all` runs a program through `tsw-host` on wasmi, as a web embedder
    would, and returns a bit for each check that passed (`host::ALL` when all
    do): an export calling host functions with a string, kept functions run
    later, a budget stop, the nesting stop on host re-entry and an async
    export resumed with `complete`.
  - `samples/`, `tests/corpus/`: programs the differential test runs.
    `tests/programs/`: programs in several files, whose main file is `main.ts`.
    `tests/ordinary/`: ordinary App programs, to count how many compile.
    `tests/rules/`: the expected message for each rejected rule example.
    `tests/test262/`: functions made from test262, JavaScript's own test suite.
  - `fuzz/`: cargo-fuzz targets, a workspace of its own.
- **Rust style** — the Google Rust Style Guide is the base. The workspace
  lints in `Cargo.toml` and the limits in `clippy.toml` hold the parts that a
  tool can check. `fuzz/Cargo.toml` repeats the workspace lints as its own
  `[lints]`, and `python3 scripts/lints.py` fails when the two differ.
  `crates/tsw`, `crates/tsw-host`, `crates/tsw-host-derive` and
  `crates/harness` are library code; `crates/cli`, `crates/bench` and `fuzz/`
  are application code.
- **Comments in code** — none, in every language, except `// SAFETY:` above an
  `unsafe` block.
- **Formatting** — `python3 scripts/fmt.py` (`--check` reports only) runs the
  pinned nightly rustfmt; the compiler stays on `rust-toolchain.toml`.
- **Run-only builds** — `tsw-host` has features `wasmi`, `wasmtime` and
  `compile`, all on by default. An embedder that loads prebuilt modules
  only turns `compile` off (`default-features = false, features = ["wasmi"]`),
  so the compiler and oxc are neither built nor linked. `python3
  scripts/run_only.py` (in CI) fails when such a build, on either engine or
  on `wasm32-unknown-unknown`, pulls in an `oxc_` crate, or when it or `tsw`
  without `compile` has a clippy warning.

## Tests

`cargo test` needs Node 22 or newer on `PATH`, or its path in `TSW_NODE`, and
the TypeScript compiler: `npm ci --prefix crates/harness` installs the version
that `crates/harness/package-lock.json` pins.

- `crates/harness/tests/differential.rs`: every export in `samples/` and
  `tests/corpus/` with scalar parameters runs in wasm and in Node with the
  same arguments, and the results must be equal. A trap in wasm must be an
  error in Node. Async exports run twice in wasm: once with every host call
  answered at once, once with every await suspended, its frame copied out,
  the heap overwritten and the frame copied back.
- `crates/harness/tests/generated.rs`: the same comparison over random
  programs, with parts in every integer type and in `f32`, and three in
  seventeen made of object types (`crates/harness/src/generator/objects.rs`): fields in
  any order, wider objects where fewer fields are asked, `readonly` fields,
  unions with any tag, optional fields read with `?.` and set with `??=`,
  spreads that leave fields out or are there only sometimes and `...rest`; and
  `throw`, `try` and
  `finally` with classes made from `Error`, jumps out of each part included
  (`crates/harness/src/generator/errors.rs`), and one in eight that changes,
  reads and walks `Map`s and `Set`s of every kind of key
  (`crates/harness/src/generator/maps.rs`) or `Record`s of each form
  (`crates/harness/src/generator/records.rs`), and one in seventeen with dates of
  every kind in lists, objects and generic calls
  (`crates/harness/src/generator/dates.rs`), and one in seventeen with random
  regular expressions, written or read with `parseRegExp`, over random texts
  (`crates/harness/src/generator/patterns.rs`), and one in seventeen that reads
  JSON texts, whole, cut short and changed, into random types and writes them
  again (`crates/harness/src/generator/json.rs`), and one in seventeen with unions
  of random kinds, changed and tested in every way
  (`crates/harness/src/generator/kinds.rs`), and one in seventeen with `unknown`
  values of every kind, inside each other, tested, thrown and sent through JSON
  (`crates/harness/src/generator/unknown.rs`), and one in seventeen with classes of
  random fields, getters, setters and static members, private ones too, called
  through an interface next to objects written as literals
  (`crates/harness/src/generator/members.rs`), and one in seventeen with
  generators that go over each other, leave early, throw and wait
  (`crates/harness/src/generator/steps.rs`), and one in seventeen with async
  functions that begin others in `Promise.all`, written, mapped and inside each
  other, change what they share, throw and are refused
  (`crates/harness/src/generator/together.rs`), and one in seventeen with functions
  that keep and change the variables around them, returned, stored, inside each
  other and in loops (`crates/harness/src/generator/keepers.rs`), and one in
  seventeen with random text types, their unions and the texts put into them,
  whole, changed and read from JSON
  (`crates/harness/src/generator/text_types.rs`);
  `TSW_GEN_CASES` sets how many (300 by default).
- `crates/harness/tests/tsc.rs`: `tsc --strict` with tsw's library over the
  samples, the corpus, the bench apps, the `fix` and `example` blocks of
  `docs/rules.md` and 300 generated programs, some of them in several files.
  `REFUSED` names each program tsw accepts and `tsc` refuses, with the error,
  and `REFUSED_GENERATED` the errors allowed in generated programs; an entry
  that no longer fails must be dropped.
  Seven programs outside the tests differ on purpose: `tsc` calls a `const`,
  or a local function without a written result, "implicitly any" when a loop's
  narrowing depends on it, it gives `xs.fill(0)` of an `(i64 | null)[]` the
  type `i64[]`, so a `let` made from it takes no list with a `null`, it takes `a` for
  `null` after `!(a ?? b)`, which is not so for an `a` of `0`, it gives
  `xs[i]` a type without `null`, so it refuses to compare
  `xs[0] ?? "other"` with `"other"` when the elements cannot be that, it
  gives `{ ...s, note: "a" }` a `note` that takes no `null`, where tsw keeps
  the type of `s`, it refuses to read the names in code that can never run
  after a call of a `never` function, once a loop or a `try` is around it, and
  its parser takes the second `<` of `a << f(g<string>(x))` for the start of
  type arguments and refuses the line.
- `crates/harness/tests/ordinary.rs`: 40 small App programs in
  `tests/ordinary/`, each written by an AI model from its request in
  `tests/ordinary/requests.md` and not changed since. All pass `tsc --strict`
  with JavaScript's library. `COMPILE` names those that tsw compiles as they
  are and `COMPILE_ONCE_FIXED` those that it compiles once the fixes of its
  errors are applied, and both must pass `tsc` with tsw's library too and match Node when
  `tests/ordinary/runs/<name>.ts` calls them; a host function that the run file
  defines itself takes the place of the program's `declare`; the test prints
  the first error of each of the others.
- `crates/harness/tests/test262.rs`: every function in `tests/test262/` in wasm
  and in Node, and `tsc --strict` over them. `differs.ts` holds those that
  must differ, since tsw keeps the counts of a duration exact where JavaScript
  rounds them; one that no longer differs fails the test. The files are made
  from a clone of test262: `npm ci --prefix scripts/test262`, `node
  scripts/test262/convert.mjs <clone> <out.json>` cuts each of its tests into
  checks as TypeScript, and `cargo run --release -p harness --bin test262 --
  <out.json>` applies the compiler's fixes, keeps what then compiles, compares
  it with Node and writes the folder again. A check that tsw refuses is left
  out, so a part added to the language brings in its checks by running this
  again; a function that lands in `differs.ts` is a fault to look at first.
- `crates/tsw/tests/library.rs`: the library's text cannot close what a
  program left open, every method of it is in `tsw.d.ts`, a module holds only
  the parts it uses, the errors of its methods, of `new Array` and of `fill`,
  and the fixes of `substring`, `isNaN` and a `$` in new text. A unit test in
  `check/library.rs` compiles every function of the library that has no type
  parameters, whether a program uses it or not.
  `tests/corpus/list_methods.ts`, `tests/corpus/list_changes.ts`,
  `tests/corpus/text_methods.ts` and `tests/corpus/number_helpers.ts` run them
  against Node, and generated programs use them too
  (`crates/harness/src/generator/lists.rs` and
  `crates/harness/src/generator/texts.rs`).
- `crates/tsw/tests/list_places.rs`: a list made with `new Array(n)` and set
  later, where its empty places are refused, what says the type it holds, and
  `Array<T>` as a type. `crates/tsw-host/tests/list_places.rs`: on wasmi and on
  wasmtime, such lists in a kept function, around an `await` with a compaction,
  to and from the host, the memory of a loop and the place of a stop for a count
  that is none. `tests/corpus/list_places.ts` runs them against Node, and
  generated programs with lists make them too.
- `crates/tsw/tests/grown_texts.rs`: only a text that a loop adds to brings the
  code that grows one. `crates/tsw-host/tests/grown_texts.rs`: on wasmi and on
  wasmtime, the memory of a text built in 30,000 rounds that also look at it, one
  that a kept function holds and one that goes on after an `await` and a
  compaction. `tests/corpus/grown_texts.ts` runs them against Node, and generated
  programs with texts have them too.
- `crates/tsw/tests/function_forms.rs`: the errors of functions without a
  written result, nested functions, patterns, rest parameters and a `switch`
  on values. `tests/corpus/inferred_*.ts`, `tests/corpus/local_functions*.ts`,
  `tests/corpus/patterns.ts`, `tests/corpus/rest_parameters.ts` and
  `tests/corpus/switch_values.ts` run them against Node, and
  `tests/corpus/changed_lists.ts` lists that change while an argument, a
  callback or a list literal is still being worked out.
- `crates/tsw/tests/any_count.rs`: function types with `...rest`, which
  functions one takes, and what it says of a parameter that may get no value.
  `crates/tsw-host/tests/any_count.rs`: on wasmi and on wasmtime, such functions
  in a kept function, after an `await` and a compaction, the memory of a loop and
  the place of a stop. `tests/corpus/any_count*.ts` run
  them against Node, and generated programs have them too (`crates/harness/src/generator/keepers.rs`).
- `crates/tsw/tests/walk_patterns.rs`: patterns that take the first values of a
  map, a set, a generator, a text and the rest that a loop goes over, what they
  refuse, the `value` of a `next()` before a test, a function told from a
  `Partial<T>` in a generic, and the size of a module.
  `crates/tsw-host/tests/walk_patterns.rs`: on wasmi and on wasmtime, the oldest
  key dropped in a kept function, a walk that goes on after an `await` and a
  compaction, the memory of a loop that takes the first of a large map, and the
  place where a computed count of `toFixed` stops the program.
  `tests/corpus/first_of_walk.ts` runs them against Node, and generated programs
  with maps and with generators use them too.
- `crates/tsw/tests/local_circles.rs`: local functions that call each other or
  use what is declared below them, and what is refused.
  `crates/tsw-host/tests/local_circles.rs`: on wasmi and on wasmtime, such ones
  in kept functions, async ones with a compaction at each wait, one that may not
  go to the host, the memory of a loop and the budget.
  `tests/corpus/local_circles.ts` runs them against Node, and generated programs
  have them too.
- `crates/tsw/tests/later_values.rs`: a variable read before every way has set
  it, in functions too, parameters that change, fields that take their type from
  a value and constructor parameters that are fields.
  `crates/tsw-host/tests/later_values.rs`: on wasmi and on wasmtime, all four in
  a kept function, after an `await` and a compaction and in a generator, their
  memory and the place of a stop. `tests/corpus/set_later.ts`,
  `tests/corpus/changed_parameters.ts`, `tests/corpus/class_fields_from_values.ts`
  and `tests/corpus/parameter_fields.ts` run them against Node, and generated
  programs use them too.
- `crates/tsw/tests/own_variables.rs`: a function that changes the variables
  around it, refused in every place where the host is seen to get it and kept
  inside the program, and no trace of it in a module without one.
  `crates/tsw-host/tests/own_variables.rs`: on wasmi and on wasmtime, such
  functions across awaits and compactions, what they gave handed to the host,
  and the place of the stop when the host gets one alone, inside a record, a
  list, a map or a class, through another function or as a result.
  `tests/corpus/own_variables.ts` runs them against Node.
- `crates/tsw/tests/assigned_values.rs`: a change inside a larger expression
  without its own parentheses, a test that sets, what the value of a change may
  be, one right after another, a place marked `!`, the fix of a loop of `exec`,
  and no second error after a test that fails.
  `crates/tsw-host/tests/assigned_values.rs`: on wasmi and on wasmtime, such
  changes in a kept function and around an `await` with a compaction, the memory
  of a loop that sets in its test and the place of a stop.
  `tests/corpus/assigned_values*.ts` and `tests/corpus/changes_in_a_row.ts` run them against Node, and generated
  programs have them in every kind of expression.
- `crates/tsw/tests/always_there.rs`: the `!` that `tsw fix` writes after a list
  element, a value read from a `Record` and after a variable that holds one, for each kind of use, and where it
  writes none. `crates/tsw-host/tests/always_there.rs`: on wasmi and on wasmtime,
  a program with these marks and the place where a missing element stops it.
- `crates/tsw/tests/written_texts.rs`: the texts written straight into calls of
  the host, in every form of an argument, in generic, async and namespaced calls
  and in each file, and the ones that go another way.
- `crates/tsw-host/tests/never_results.rs`: on wasmi and on wasmtime, functions
  of the host that never return, plain ones, methods, async ones, one from data
  that returns all the same, function values both ways, and in a world.
  `crates/harness/tests/never_abi.rs`: a host that returns from one stops the
  program there. `tests/corpus/never_returns.ts` runs them against Node, and
  generated programs call them too.
- `crates/tsw/tests/type_operators.rs`: values against a type made from another
  one, and the errors of a type that cannot be made.
  `crates/tsw/tests/left_out.rs`: what the error says for `enum`, overloads,
  `abstract`, a class that extends another, mapped and conditional types and
  `for ... in`. `tests/corpus/type_operators.ts` runs such types against Node.
- `crates/tsw/tests/elsewhere.rs`: what the error says for `setTimeout`, `fetch`,
  `Intl` and other names from browsers and Node, for `3n`, `void 0` and a class or
  a type inside a function, and that such a name of the program's own is used.
- `crates/tsw/tests/number_unions.rs`: which numbers a union of numbers takes,
  where a list or an object of them goes and a `switch` on all of them.
  `crates/tsw-host/tests/number_unions.rs`: on wasmi and on wasmtime, kept
  functions, map keys, an `await` with a compaction and JSON.
  `crates/tsw-host/tests/number_choices.rs`: on both, unions of numbers to and
  from the host, typed and as `Val`, inside other types, in functions both
  ways, in a world, and a number that is no member refused.
  `crates/harness/tests/choice_abi.rs`: such a number stops the program when
  a host lets it in. `tests/corpus/number_unions.ts` runs them against Node, and generated
  programs have them as fields, as keys and in JSON.
- `crates/tsw/tests/text_types.rs`: which texts and templates a text type takes,
  in generic calls too, what a test of one tells, what it is made of and the
  size of a module. `crates/tsw-host/tests/text_types.rs`: on wasmi and on
  wasmtime, texts to and from the host, typed and as `Val`, in a world, in a kept
  function, after an `await` and a compaction, the place where `as` stops, the
  memory of a loop, records with such keys, and random texts that the module and
  the host judge alike.
  `crates/harness/tests/form_abi.rs`: a text without the form stops the program
  when a host lets it in. `tests/corpus/text_types*.ts` run them against Node, and
  generated programs have them (`crates/harness/src/generator/text_types.rs`).
- `crates/tsw-host/tests/await_parts.rs`: on wasmi and on wasmtime, an `await`
  inside expressions, with a compaction at each wait: what was worked out before
  it, a host that refuses there, the place of a stop after it and the budget of
  a loop whose test waits. `tests/corpus/await_parts.ts` runs the same against
  Node with the order of every step, and generated programs wait inside
  expressions too.
- `crates/tsw/tests/plain_unions.rs`: what a value of several kinds refuses
  before a test and which test the error names, tests that always give the same,
  the kinds that nothing tells apart, unions made of others and taken apart, and
  that they stay in the program. `crates/tsw-host/tests/plain_unions.rs`: on
  wasmi and on wasmtime, values of every kind that a kept function holds and
  that go on after an `await` and a compaction, constant ones, the memory of one
  that changes its kind and JSON. `tests/corpus/plain_unions*.ts` run them
  against Node.
- `crates/tsw/tests/unknown.rs`: what goes into an `unknown`, what one refuses
  before a test, what `as` and a guard tell of it, places that take their type
  from one, and the size of a module that writes one.
  `crates/tsw-host/tests/unknown.rs`: on wasmi and on wasmtime, `unknown`
  values that a kept function holds and that go on after an `await` and a
  compaction, a wrong `as`, one that is thrown, JSON of any shape and the memory
  of a loop. `tests/corpus/unknown_*.ts` run them against Node.
- `crates/tsw/tests/told_lists.rs`: an `unknown` that a guard or `as` says is a
  `readonly string[]`, which types can be told, that it is only read and with
  what it is compared, and the size of a module.
  `crates/tsw-host/tests/told_lists.rs`: on wasmi and on wasmtime, such lists in
  a kept function, after an `await` and a compaction, to the host, the place of a
  stop and the memory of a loop. `tests/corpus/told_list*.ts` run them against
  Node, and generated programs with `unknown` have them too.
- `crates/tsw/tests/casts.rs`: what `as` and `satisfies` take and refuse, and
  the fix of `<T>x`. `crates/tsw-host/tests/casts.rs`: on wasmi and on wasmtime,
  a value of another type than `as` says stops the program, and a constant
  made with `as` is made once. `tests/corpus/casts.ts`,
  `tests/corpus/constant_casts.ts` and `tests/corpus/satisfies.ts` run them
  against Node, and generated programs use `as` on their unions.
- `crates/tsw/tests/none_left.rs`: `never` for a value that no case leaves and
  what its error names, functions of a `number` where whole numbers are given,
  and a mapped type written as a `Record`.
  `crates/tsw-host/tests/number_callbacks.rs`: on wasmi and on wasmtime, such
  functions kept by the host, after an `await` and a compaction, the memory of a
  loop and the place of a stop past 2^53. `tests/corpus/number_callbacks.ts` and
  `tests/corpus/never_left.ts` run them against Node, and generated programs have
  both.
- `crates/tsw/tests/type_guards.rs`: the errors of functions that return
  `x is T`, what `filter`, `find` and `reduce` without a start give, and a
  `number` where only a whole number goes. `crates/tsw-host/tests/type_guards.rs`:
  on wasmi and on wasmtime, a guard whose yes or no is wrong, a place or a count
  that is not whole and `reduce` of an empty list stop the program at their
  line, and a `RangeError` reaches the host. `tests/corpus/type_guards.ts`,
  `tests/corpus/number_places.ts`, `tests/corpus/error_kinds.ts` and
  `tests/corpus/own_error_kinds.ts` run them against Node.
- `crates/tsw/tests/class_members.rs`: the errors of `#name`s, getters and
  setters, static members and a private constructor, and the fix of a static
  field. `tests/corpus/private_names.ts`, `tests/corpus/accessors.ts` and
  `tests/corpus/static_members.ts` run them against Node.
- `crates/tsw/tests/interface_methods.rs`: the errors of `implements`, of the
  methods that an object type may have, of methods in object literals and of
  `instanceof`, and when a callback given to such a method leaves its call
  or goes to the host.
  `crates/tsw-host/tests/interface_methods.rs`: on wasmi and on wasmtime, a
  stop inside such a call with its call stack, the budget it spends and async
  ones that wait for the host. `tests/corpus/methods_in_types.ts` runs them
  against Node.
- `crates/tsw/tests/tag_sets.rs`: members of a union whose tag has several
  literals, what a test of one leaves and what they refuse.
  `crates/tsw-host/tests/tag_sets.rs`: on wasmi and on wasmtime, such a member
  as one case for each kind, and alone as a record with an enum.
  `tests/corpus/tag_sets*.ts` and `tests/corpus/field_by_kind*.ts` run them
  against Node.
- `crates/tsw/tests/told_by_field.rs`: unions told apart by the fields their
  members have, what `in` asks and refuses, its fixes, and an object with the
  fields of two members on every way into such a union.
  `crates/tsw-host/tests/told_by_field.rs`: on wasmi and on wasmtime, such
  objects in a kept function, after an `await` and a compaction, the place of a
  stop, the memory of a loop and the errors of JSON. `tests/corpus/told_by_field*.ts`
  run them against Node, and so do the generated object types
  (`crates/harness/src/generator/objects/told.rs`).
  `crates/tsw-host/tests/objects_by_field.rs`: on wasmi and on wasmtime, such
  objects to and from the host, typed and as `Val`, in a world, in a kept
  function, after an `await` and a compaction, the memory of a loop, and forms
  or values that do not fit refused. `tests/corpus/crossing_by_field.ts` sends
  them through a `Cell` next to Node.
- `crates/tsw/tests/small_forms.rs`: arrows that pass an async call on, parts of
  an `as const` that keep their type, spreads that are there only sometimes,
  `this` as a type, a field whose type differs by kind, and the fixes of a
  missing first value, a generic export and an empty list where a map goes.
  `crates/tsw-host/tests/small_forms.rs`: on wasmi and on wasmtime, the same in
  a kept function, after an `await` and a compaction and to the host.
  `tests/corpus/passed_calls.ts`, `tests/corpus/as_const_parts.ts`,
  `tests/corpus/spread_when.ts` and `tests/corpus/this_type.ts` run them against
  Node.
- `crates/tsw/tests/field_arrows.rs`: class fields that hold arrow functions, with
  and without a written type, a field read before it is set, and what a function
  for the host refuses. `crates/tsw-host/tests/field_arrows.rs`: on wasmi and on
  wasmtime, such objects after an `await` and a compaction, the stop when one goes
  to the host, the memory of a loop and the place of a stop in one.
  `crates/tsw/tests/own_text.rs`: which objects are written as text, in a template
  and by `join`. `crates/tsw/tests/taken_names.rs`: the functions of the language
  that may be used as a value and those that may not. `tests/corpus/field_arrows.ts`,
  `tests/corpus/own_texts.ts`, `tests/corpus/flat_values.ts`,
  `tests/corpus/math_values.ts`, `tests/corpus/list_from.ts` and
  `tests/corpus/together_from.ts` run them against Node, and generated programs
  use them too.
- `crates/tsw/tests/found_types.rs`: type arguments found beside an empty list or
  a `null` and in calls inside each other, `void`, `never` and `object` as type
  arguments, constants that hold functions, lists of texts that sort by
  themselves, keys named by their literals in a spread, whole records, and
  `String` and `Boolean` given to `map`.
  `crates/tsw-host/tests/found_types.rs`: on wasmi and on wasmtime, the same in a
  kept function and after an `await` and a compaction, a stop in a constant's
  function and in a record that lacks a key, and the memory of a loop.
  `tests/corpus/found_beside_empty.ts`, `tests/corpus/constant_functions.ts`,
  `tests/corpus/void_arguments.ts`, `tests/corpus/never_arguments.ts`,
  `tests/corpus/object_constraint.ts`, `tests/corpus/named_keys.ts`,
  `tests/corpus/sorted_texts.ts` and `tests/corpus/string_boolean_calls.ts` run
  them against Node, and the generated object types have some of them.
- `crates/tsw/tests/four_forms.rs`: what `parseI64` with a base,
  `encodeURIComponent`, a `Record` with number keys and `*[Symbol.iterator]()`
  take and refuse, generic ones too, functions whose result is a union of
  numbers, and the copy of a list kept in another form.
  `crates/tsw-host/tests/four_forms.rs`: on wasmi and on wasmtime, a `URIError`
  that reaches the host with its place, every base against Rust, records with
  number keys both ways, typed and as `Val`, in a world too, an object that a
  kept function and an async export loop over, and the memory of a loop.
  `tests/corpus/address.ts`, `tests/corpus/number_bases.ts`,
  `tests/corpus/numbered_records.ts` and `tests/corpus/own_walks.ts` run them
  against Node, and generated programs use them too.
- `crates/tsw/tests/object_keys.rs`: the keys that `p[key]` takes and refuses,
  what may be set by one, and constants that read others by place and by key.
  `crates/tsw-host/tests/object_keys.rs`: on wasmi and on wasmtime, keys that
  the host gives, in a kept function and after an `await` and a compaction, a
  getter that runs only when it is named, and a loop that leaves no memory
  behind. `tests/corpus/object_keys.ts` runs them against Node, and so do the
  generated object types (`crates/harness/src/generator/objects/keyed.rs`).
- `crates/tsw/tests/constant_tables.rs`: rows of constants that hold whole
  numbers in one and fractions in another, read by key, in a list, a condition
  and after `??`, and what no row can be. `crates/tsw-host/tests/constant_tables.rs`:
  on wasmi and on wasmtime, such rows to the host, in a kept function, after an
  `await` and a compaction, the place of a stop and the memory of a loop.
  `tests/corpus/constant_tables.ts` runs them against Node, and generated programs
  have them too (`crates/harness/src/generator/objects/keyed.rs`).
- `crates/tsw/tests/constant_lists.rs`: `Object.keys`, `values` and `entries` of
  a constant object, their types, the objects that are refused, a constant of
  another file, and a field after a spread that has a type of its own.
  `crates/tsw-host/tests/constant_lists.rs`: on wasmi and on wasmtime, such lists
  to the host, in a kept function, after an `await` and a compaction, the place
  of a stop and the memory of a loop. `tests/corpus/constant_lists.ts`,
  `tests/corpus/constant_entries.ts` and `tests/corpus/spread_over.ts` run them
  against Node, and generated programs have them too
  (`crates/harness/src/generator/objects/keyed.rs`).
- `crates/tsw/tests/same_meaning.rs`: the fixes of number tests, of a condition
  on `x?.trim()` and of a method that may be left out keep what the program
  means, what `{ ...doc, [key]: value }` and an empty record refuse in a generic,
  and calls inside each other that do not fit. `crates/tsw-host/tests/field_updates.rs`:
  on wasmi and on wasmtime, such updates in a kept function and sets of a union
  after an `await` and a compaction, groups, the place of a stop and the memory
  of a loop. `tests/corpus/placed_literals.ts` and
  `tests/corpus/generic_updates.ts` run them against Node.
- `crates/tsw/tests/generics.rs`: the errors of a generic that nothing uses, of
  a type argument outside its constraint and of defaults, the use that an error
  names, generic methods and generic functions inside others, what a part of a
  `T` that a test only left refuses, and what the check for every type leaves in
  a module, which is nothing. `crates/tsw-host/tests/generics.rs`: on wasmi and
  on wasmtime, records of the host through generics and back, a kept function
  and an `await` with a compaction, generic methods and local generics in both,
  a stop in one, `x as T` and the memory of a loop of spreads.
  `tests/corpus/constraints.ts`, `tests/corpus/generic_methods.ts` and
  `tests/corpus/generic_locals.ts` run them against Node, and so do the generated
  object types (`crates/harness/src/generator/objects/generics.rs`).
- `crates/tsw/tests/tuples.rs`: the errors of tuples, what a generic call
  finds from them, a list checked twice leaving no function behind, `as
  const`, and one that crosses to the host. `tests/corpus/tuples.ts` runs them against
  Node, and generated object types have tuple fields.
- `crates/tsw/tests/tuple_lists.rs`: what a tuple refuses as a list, the fixes
  that copy, a new list given as a tuple with `as`, and a number in a new `Map`
  or `Set` that becomes a `number` only where it must.
  `crates/tsw-host/tests/tuple_lists.rs`: on wasmi and on wasmtime, tuples read
  as lists in a kept function and around an `await` with a compaction, the place
  of a stop where a list has another count, and the memory of a loop.
  `tests/corpus/tuple_lists.ts`, `tests/corpus/tuple_waits.ts`,
  `tests/corpus/wider_maps.ts` and `tests/corpus/mixed_flat.ts` run them against
  Node, and so do the generated object types
  (`crates/harness/src/generator/objects/pairs.rs`).
- `crates/tsw/tests/collections.rs`: the errors and fixes of `Map` and `Set`,
  what a key may be, constant ones and the size of a module that reads one.
  `crates/tsw-host/tests/collections.rs`: on wasmi and on wasmtime, a kept
  function that holds them, their walks after an `await` and a compaction,
  the budget of a walk, the memory of one that keys come to and leave, and a
  constant one. `tests/corpus/maps.ts`, `tests/corpus/maps_async.ts` and
  `tests/corpus/constant_maps.ts` run them against Node.
- `crates/tsw/tests/same_one.rs`: which objects, lists and functions `===`, a
  key and `includes` compare, a new one written on the spot, the fix of
  `Object.is` and the size of a module that compares functions.
  `crates/tsw-host/tests/same_one.rs`: on wasmi and on wasmtime, sets and maps of
  objects and functions after an `await` and a compaction, during a walk, in a
  kept function and as constants, what comes back from the host, and the memory
  of a loop. `tests/corpus/same_one.ts` runs them against Node, and generated
  programs have such keys too.
- `crates/tsw/tests/generators.rs`: the errors and fixes of `function*` and
  `yield`, where a generator goes, and what a function that runs later may not
  do with one or with the walk of a map. `crates/tsw-host/tests/generators.rs`:
  on wasmi and on wasmtime, generators that go on after an `await` and a
  compaction, in a kept function, the budget and the memory of one without an
  end, and the place of a stop and of an error in one.
  `tests/corpus/generator*.ts` run them against Node.
- `crates/tsw/tests/together.rs`: the errors and the fix of `Promise.all`, a
  place without a value and a module without it.
  `crates/tsw-host/tests/together.rs`: on wasmi and on wasmtime, answers that
  come in any order with a compaction between them, the first error in time, a
  stop in one of the calls, a wrong ticket, several tasks that wait side by
  side, the budget, resources and function values that begin calls, a kept
  function and the memory of a loop. `tests/corpus/together.ts` runs it against
  Node with the order of every step. In both test hosts the answers of a call
  that waits on several come in the same mixed order.
- `crates/tsw/tests/console.rs`: what `console` refuses, the imports it makes
  and a world with and without them. `crates/tsw-host/tests/console.rs`: on
  wasmi and on wasmtime, a host that keeps the lines, before and after an
  `await`. `tests/corpus/console.ts` compares the lines with Node, as the
  harness does for every program: `Program::take_said` in `wasm.rs`, `__said`
  in the oracle.
- `crates/tsw/tests/dates.rs`: the errors and fixes of `Temporal` and `Date`,
  which host functions a program imports, a world without them and a program
  whose own names hide them. `crates/tsw-host/tests/dates.rs`: on wasmi and on
  wasmtime, a host's clock and time zones, a zone it does not know, dates that
  a kept function holds and that go on after an `await`, and a walk over the
  days of a century. `tests/corpus/dates*.ts` compare them with
  the package `temporal-polyfill` in Node, since Node 22 has no `Temporal`;
  both hosts give one fixed time and one time zone, and
  `crates/harness/src/clock.rs` reads the zones from `jiff`'s own copy of the
  time zone database.
- `crates/tsw/tests/regex.rs`: the errors and fixes of regular expressions,
  what a match holds, where a pattern with `g` is refused, and only the used
  patterns in a module. `crates/tsw-host/tests/regex.rs`: on wasmi and on
  wasmtime, searches of long texts with no budget to spend, a back-reference
  that spends it, patterns and matches that a kept function holds and that go
  on after an `await` and a compaction, and a pattern from a list with the
  wrong flags. `crates/tsw-host/tests/parsed_regex.rs`: the same for patterns
  that `parseRegExp` reads, with the reasons it gives, patterns made to be
  large, and every property against the written pattern.
  `tests/corpus/regex.ts` and `tests/corpus/regex_in_a_row.ts` run them against
  Node.
- `crates/tsw/tests/json.rs`: the errors and fixes of `parseJson` and `JSON`,
  the types without a form in JSON and the size of a module that reads or
  writes one. `crates/tsw-host/tests/json.rs`: on wasmi and on wasmtime, the
  error for each way a text does not fit, nesting past the limit both ways,
  values that a kept function holds and that go on after an `await` and a
  compaction, and a long text on a small budget.
  `crates/tsw-host/tests/number_read.rs`: `parseF64` and an `f32` in JSON
  against Rust, with texts halfway between two numbers and hundreds of digits.
  `tests/corpus/json.ts` runs them against Node, where
  `crates/harness/src/js/json.rs` prints each type as a shape that the oracle
  checks what `JSON.parse` gives against; the oracle does not say where a text
  does not fit, so only the start of that error is compared.
- `crates/tsw/tests/bytes.rs`: the errors and fixes for JavaScript's names for
  bytes, text put where bytes go, and the size of a module that uses them.
  `crates/tsw-host/tests/bytes.rs`: on wasmi and on wasmtime, random bytes read
  as text against Rust, a long file to base64 and back on no budget, bytes in
  records, options and host functions, lists of other number types, which cross
  in one copy too, and bytes that a kept function holds and that go on after an
  `await` and a compaction. `tests/corpus/bytes.ts` runs the four functions on
  random and broken input against Node.
- `crates/tsw/tests/text_order.rs`: what `localeCompare` refuses, with and
  without a fix, and the table once in a module that calls it.
  `crates/tsw-host/tests/text_order.rs`: on wasmi and on wasmtime, names
  sorted, in a kept function too, marks in any order and the memory of a loop.
  `crates/harness/tests/order.rs`: the table is the one made from the data,
  every character but the Chinese ones stands where Node puts it, random texts
  of many scripts compare as in Node, which gets them in Unicode's form NFD,
  since its own order depends on the form there, and the forms of one text are
  equal; `TSW_ORDER_CASES` sets how many (40,000 by default).
  `tests/corpus/text_order.ts` and generated programs run it against Node too.
- `crates/tsw/tests/records.rs`: the errors and fixes of `Record`, `Partial` of
  one and the functions of `Object`, and the size of a module with constant
  ones. `crates/tsw-host/tests/records.rs`: on wasmi and on wasmtime, records
  that a kept function holds and that go on after an `await` and a compaction,
  keys that JavaScript finds in every object, and the memory of one that keys
  come to and leave. `tests/corpus/records.ts` runs them against Node.
- `crates/harness/tests/rules.rs`: the examples in `docs/rules.md`; each
  rejected example's error must carry its rule's code, and every code the
  compiler gives must have a `###` heading there.
  `TSW_BLESS=1` rewrites `tests/rules/` from the compiler's messages.
- `crates/cli/tests/cli.rs`: the `tsw` command, its JSON (one object from
  every command), its fixes and its exit codes.
  `crates/cli/tests/lsp.rs`: the language server, spoken to over pipes.
- `crates/tsw/tests/interface_section.rs`: the `tsw.interface` section holds
  `Output::interface`, stays when the sites are stripped, reads back every
  WIT type, is replaced by `write_interface`, and reads as `None` when cut
  short, followed by more bytes, in a later format, counting past its data,
  nested past the limit, empty or missing.
- `crates/tsw/tests/interface_names.rs`: the names of an export's parameters
  and types in the interface, generic types too, the types read back as a
  world's, a program compiled against a world, and the host functions each
  export can reach.
- `crates/tsw/tests/front_end.rs`: errors that the front end reports instead
  of panicking or overflowing its stack (a constructor without a body,
  nesting in a program of several files), the place of a name declared
  twice, literal sets and trap sites when the checker tries a step again,
  and `Fix::apply` on a span outside the text, which gives `None`.
- `crates/harness/tests/string_abi.rs`: strings passed to a kept function
  through `cabi_realloc`, with bytes that are not UTF-8 stopping the program.
- `crates/harness/tests/records.rs`: records, lists and `T | null` passed to
  and from host functions, kept functions and a `Cell<Row[]>`, an `f32` host
  result and an async host function in a namespace, compared with Node; a
  tagged union through `harness::canon` in memory and flat.
  `crates/harness/tests/record_abi.rs` calls exports with records and lists
  through `harness::canon`, the host-side canonical ABI of `tsw-host`, written
  apart from the compiler, and checks that a list or option the program did
  not hand out stops it.
- `crates/harness/tests/imports.rs`: programs in several files compared with
  Node, those in `tests/programs/`, a folder for each, included, and the errors
  for imports. `crates/harness/src/js/modules.rs` prints each file as a function
  with its own names, so Node sees only what a file imports.
  `harness::split` cuts a program into files that import each other, by name,
  under another name or with `import * as`, and from a file that only exports
  again, where several files use the same top-level names; `generated.rs` and
  the differential fuzz target run a part of every kind of program that way,
  and a split program must compile to the same wasm as the program in one file.
- `crates/tsw/tests/trees_across.rs`: a type that holds itself is one type
  however it is written, a union of kinds in any order, what neither may hold, and the
  size of a module that sends a tree. `crates/tsw-host/tests/kinds_and_trees.rs`:
  on wasmi and on wasmtime, both kinds each way, typed and as `Val`, generic, inside
  other types, after an `await`, in a kept function, in a world, too deep,
  and with another type than the host's. `crates/harness/tests/kinds_abi.rs`: a host that gives a
  kind past the last one, a pointer that is no such block or a tree that holds
  itself stops the program. `tests/corpus/crossing_kinds.ts` and
  `tests/corpus/crossing_trees.ts` run them against Node, and generated programs send
  their unions of kinds and their JSON types through a `Cell`.
- `crates/harness/tests/nullable_parts.rs`: `T | null` fields of object
  types, tagged-union variants and classes, and arrays of `T | null` for
  numbers, booleans, string unions, strings and records (indexing past the
  end, array methods, sort, spread, constants, async and a collection),
  compared with Node.
- `crates/harness/tests/string_unions.rs`: string literal unions compared
  with Node, and their errors. `crates/harness/tests/enum_abi.rs` calls
  exports that take and return a named union as a WIT `enum`, in records,
  lists and options, and checks that a case past the last one stops the
  program. Generated programs use a `Size` union too.
- `crates/harness/tests/decimal_abi.rs`: a decimal with more than 28 digits
  after the point, a stray flag bit or a negative zero, and a `Places` past
  28, passed to an export, stop the program.
- `crates/harness/tests/to_fixed.rs`: f64 `toFixed` from 0 to 28 digits on
  wasmi and wasmtime, checked against the exact value that Rust prints.
- `crates/harness/tests/trap_sites.rs`: traps of each kind, in a callee, in
  deep recursion and in a program of several files, read back as source
  places on wasmi and wasmtime.
- `crates/harness/tests/call_stack.rs`: with the option on, a trap in a
  nested call gives every call that led to it, deep recursion keeps the
  innermost 256, a call that returns leaves `__depth` where it was, and the
  ring starts at the depth the host gave, on wasmi and wasmtime. With
  `TSW_CALL_STACK` set, the harness compiles every program with the option
  and checks that each call that returns leaves `__depth` at zero; CI runs
  the harness that way too.
- `crates/harness/tests/numbers.rs`: host functions that take and give
  every number type, alike on wasmi and wasmtime: a conversion to `f32`
  rounds to nearest, one to an integer type stops the program outside its
  range, a small integer the host gives is cut to its type and a `u64`
  crosses whole; the imports' wasm and WIT types, resource methods, a host
  Promise and an export; a world with every number type, and every type
  used inside the program. `tests/corpus/sized.ts` runs the same types
  against Node: records, classes, arrays, closures, an await, text and
  conversions.
- `crates/harness/tests/namespaces.rs`: host functions in
  `declare namespace` import from a wasm module per namespace, under the
  names `calc.f` in the interface; the same name in two namespaces on wasmi and
  wasmtime; a world's `import calc: interface { ... }`, its printed
  declarations and checks; what a namespace may not hold; merged namespaces
  and one imported from another file.
- `crates/harness/tests/handoff_await.rs`: an `await` that waits after a
  function was handed to the host keeps the function, ready or suspended.
- `crates/harness/tests/world_types.rs`: a world's records and enums in its
  printed declarations, by their world names, and read back; a program
  compiled against the world using them; a generic handle named with a
  record's name; a list of a union in parentheses; a generic import serving a
  record of the world's; `option<T>` record fields and list elements of
  numbers and booleans.
- `crates/harness/tests/async_errors.rs`: the errors and fixes for `await`
  where it may not stand, a Promise passed along, a field or a method, and
  `async` inserted where it may. `crates/harness/tests/async_params.rs`:
  async exports that take strings, lists and records, compared with Node.
  `crates/harness/tests/kept_async.rs`: async kept functions compared with
  Node, in the interface, their mismatch errors, and `async` added to a plain
  arrow. `crates/harness/tests/handoff_async.rs`: a hand-off before or after
  a wait, in an `async` export, method or kept function, matches Node.
- `crates/harness/tests/budget.rs`: the run budget: one unit each time round
  a loop and per recursive call, every loop form and recursion through two
  functions stopped, calls that do not recur free, and one unit per callback
  of an array method; without a budget nothing stops.
- `crates/harness/tests/case.rs`: `toLowerCase` and `toUpperCase` over every
  code point, final sigma, mixed text and ASCII runs, compared with Node.
  `crates/harness/tests/strings.rs`: f64 written into a template string,
  compared with Node.
- `crates/harness/tests/decimal.rs`: decimal arithmetic and `toFixed` against
  `rust_decimal` on both engines, where it stops because it cannot be exact,
  and the digits and `Places` checked when compiling.
- `crates/harness/tests/inbox.rs`: strings passed through the inbox, through
  `cabi_realloc` or past the inbox's end, as arguments and returns, and bad
  bytes there stopping the program.
- `crates/harness/tests/long_code.rs` and
  `crates/harness/tests/nesting.rs`: long chains and deep nesting compile in
  linear time and match Node, code past the depth limit or arrays nested past
  the type limit get a clear error, type names in a circle too, and small
  code compiles on a small stack.
- `crates/harness/tests/memory.rs`: the module allows the whole 4 GiB, a host
  limit stops a program that keeps allocating, without one it grows past
  256 MiB, and a string past the longest length traps.
- `crates/harness/tests/world.rs`: reading a WIT world's exports, imports,
  resources and types (a `variant` as a tagged union whose case's field is
  named after the case), what it cannot read, and a program checked against
  it: a missing or extra export, async against sync, a type mismatch with
  both shapes, records and lists by shape, only the entry file checked; the
  world's declarations as the program's prelude, with lines and trap sites
  counted from the program; a declaration the world has, dropped by its fix;
  open exports; the declarations read back as the world, every cut of them read without a
  panic, and reading errors with their line.
- `crates/tsw/tests/parser_limits.rs`: nested angle brackets and parentheses
  rejected quickly, the fuzz input of issue 57 and more than 16 open `<(`
  stopped before parsing in `compile` and `compile_files`, while comparisons
  and generic calls stay uncounted. `crates/tsw/tests/type_pass.rs`: when the checker tries
  a step again, no generic instance or kept function is left behind, so the
  wasm is the same as with the types written out.
- `crates/web-probe/tests/native.rs`: the probe's programs compile natively
  and its `tsw-host` checks pass natively.
- `crates/web-probe/tests/web.rs`: runs `compile_all` and `host_all` of the
  probe built for `wasm32-unknown-unknown` on wasmtime and on wasmi, so the
  compiler and `tsw-host` keep running where `std` has no clock, threads or
  files and the stack is the module's own. Build it with
  `cargo build -p web-probe --target wasm32-unknown-unknown --release` and
  give the module's path in `TSW_WEB_PROBE`; without it the test does
  nothing. CI's `web` job does both, for a release and a debug build.
- `crates/tsw-host/tests/basic.rs`, `crates/tsw-host/tests/boundary.rs`,
  `crates/tsw-host/tests/budget.rs`,
  `crates/tsw-host/tests/guest_input.rs`,
  `crates/tsw-host/tests/wide_calls.rs`,
  `crates/tsw-host/tests/prebuilt.rs`,
  `crates/tsw-host/tests/trap_reports.rs`,
  `crates/tsw-host/tests/stops.rs`,
  `crates/tsw-host/tests/scope.rs`,
  `crates/tsw-host/tests/lent_scope.rs`,
  `crates/tsw-host/tests/async_methods.rs`,
  `crates/tsw-host/tests/async_answers.rs`,
  `crates/tsw-host/tests/async_nullable.rs`,
  `crates/tsw-host/tests/host_world.rs`,
  `crates/tsw-host/tests/dyn_host.rs`,
  `crates/tsw-host/tests/tagged.rs`,
  `crates/tsw-host/tests/decimals.rs`,
  `crates/tsw-host/tests/generic_host.rs`,
  `crates/tsw-host/tests/generic_types.rs`,
  `crates/tsw-host/tests/nullable_parts.rs` and
  `crates/tsw-host/tests/control_flow.rs`:
  every test runs on wasmi and on wasmtime. They cover typed exports and host
  functions with records, enums, options, lists and strings (records with
  `T | null` fields and lists of `T | null` both ways), values spilled to
  memory past 16 flat parameters (host functions, one that also takes a
  function, a host function of small integers and exports), booleans that come in as values other than 0 or 1, refused
  types and imports, the ABI version
  check, trap places, the memory cap, functions the host keeps and runs later,
  async exports, async host answers of strings, records, options and
  nothing given at once or later, async results of `T | null` for
  numbers, booleans, string unions, decimals and handles (from host
  functions, resource methods, the program's own functions, exports and kept
  functions, typed and as `Val`), kept async functions and async resource
  methods completed
  by the host (and resumed after their resource is freed, a use of it
  then stopping the program), resources
  (taken and freed by the host, a freed handle stopping the program at its
  use, and the handles kept functions and waiting tasks hold and let go of,
  in `crates/tsw-host/tests/resources.rs`),
  host functions in namespaces, the world a host builds from its
  registrations (its declarations and their reading back, a script compiled
  against it and run, a script that declares a host function itself refused, and wrong registrations
  refused), functions registered from data (a method taking a tagged union, a
  named record and an enum, a callback called and one kept, an async answer
  now and later, in the world's declarations, run with `Val` lists through
  calls, kept functions, async calls and `complete`, and a count or a value
  that does not fit refused as a type error, from the host and to it), generic host functions and resources (one registration serving
  `i64`, a record the script declares, a list of it, two type arguments, a
  generic callback and a generic async answer, an exact registration
  winning, their generic declarations, and a registration or a value that
  does not fit refused), generic world types (`Sides<T>`, a generic
  tagged union and one generic type inside another, declared once, used with
  their arguments, read back, compiled against and run, taken by a generic
  host function, and an instance or a type that does not fit refused), a
  prebuilt module run from its bytes alone,
  with or without its sites, and refused when its interface section does not
  read or does not match the host, every number type as an argument and
  a result, in records, lists and options, as an async answer and as `Val`,
  and a small type's overflow stopping where it happens (in
  `crates/tsw-host/tests/numbers.rs`), a whole number past 2^53 stopping where
  it would become a `number`, the exact remainder of floats against Rust's,
  and the errors for a `number` put into a whole number (in
  `crates/tsw-host/tests/mixed_numbers.rs`),
  tagged unions both ways
  (whole, in records, lists and options, as an async answer and past 16
  flat values, as `Val::Tagged`, their declarations read back, a case or
  field that does not fit refused, and a host union whose kinds differ not linking), decimals and `Places`
  both ways (every digit and scale kept, in records, lists and options, as
  `Val`, as an async answer, and a decimal the program does not make
  refused), and the run budget (per call,
  per stretch between awaits, shared with host calls, lifted again, spent by
  array-method callbacks and by calls back through the host), trap kinds
  and places inside callbacks and after calls, why a program stopped
  (budget, memory, stack, nesting, freed handle, program check), a nesting
  limit the host raises, lowers or sets to none, with and
  without sites, with the same message on both engines, a scope moved in
  for one call and back (also when the call stops), a borrowed scope and
  one that is not `Send` lent to every entry point, before and after an
  `await`, again to a nested call, hidden from one while its caller holds
  it, and gone after a host function panics, host functions running
  kept functions under the nesting limit, `switch` with a `default`,
  the statement forms of `await`, names that hide a function, and what a
  kept function captures.
- `crates/tsw-host/tests/whole_types.rs`: on wasmi and on wasmtime, tuples,
  maps, sets, records and dates both ways, typed and as `Val`, inside each
  other and in records, as an async answer, in a world's declarations and
  through a generic host function, and what `world()` and the host refuse.
  `crates/tsw-host/tests/broken_values.rs`: a host that gives a key twice, a
  record without a key, or a date, a zone or a duration that is none stops the
  program, and a host refuses the same from a program.
  `tests/corpus/crossing.ts` sends each kind through a `Cell` next to Node, and
  so do the generated programs with maps, records, dates and JSON.
- `crates/tsw-host/tests/function_values.rs`: on wasmi and on wasmtime,
  function values in records, lists, class fields and `T | null` fields, a
  host function's name used as a value, functions returned with the consts
  they copied, a staying function sharing a `let`, a value held in a
  variable handed to the host and run later, async values awaited while the
  host answers later, and the errors for a `let` used by a function that
  goes to the host and a nullable value called unchecked; an async value held in a
  variable is handed to the host, kept, started and completed.
- `crates/tsw/tests/worked_out.rs`: constants set by a call: one that throws,
  stops, takes too long or too much memory, asks the host or uses what stands
  below it, each with its line and in several files, values that would change
  later, methods that only read a constant, and the size of a module.
  `crates/tsw-host/tests/worked_out.rs`: on wasmi and on wasmtime, such values
  given to the host, constant functions in a kept function, after an `await` and a
  compaction, the memory of a loop and the place of a stop.
  `crates/harness/tests/worked_out.rs`: what a call gives as a constant is what it
  gives while the program runs, over the functions of generated programs, and
  the constants of generated programs with objects, maps, records, dates and
  JSON stay the same when each one comes from a call. `TSW_WORKED_CASES` sets how
  many programs and `TSW_WORKED_FROM` the first seed.
  `tests/corpus/worked_out*.ts` run them against Node.
- `crates/tsw/tests/lent_values.rs`: a constant given to a function that only
  reads it, in every form of a function, what changes or keeps it with the line
  that the error names, what the call gives back, circles, and that the module
  holds each function once. `crates/tsw-host/tests/lent_values.rs`: on wasmi and
  on wasmtime, the same in a kept function, after an `await` and a compaction,
  the memory of a loop and the place of a stop. `tests/corpus/lent_*.ts` run them
  against Node, and so do the generated object types
  (`crates/harness/src/generator/objects/lent.rs`).
  `tests/corpus/wider_callbacks.ts` gives objects with more fields to the
  callbacks of array methods.
- `crates/tsw/tests/readonly_values.rs`: where a list written `readonly` goes,
  an object literal made for a readonly place, and functions whose types
  differ in what is readonly. `crates/tsw-host/tests/readonly_values.rs`: on
  wasmi and on wasmtime, constants, captured rows and results given to the
  host as they are, `readonly` in a world's declarations, a host's function
  used where its result is only read, a generic host function named without
  `readonly`, and two types of one shape in functions that cross.
  `tests/corpus/readonly_functions.ts` runs the same forms against Node.
- `crates/tsw-host/tests/host_fn_values.rs`: on wasmi and on wasmtime, a
  `HostFn` given to an export, one a host function gives, one handed back
  to the host, one held by a kept function (run before and after a
  compaction, and freed with the block that held it), an async one awaited
  and answered later, a held function given to an async export that waits
  while the host compacts, a function an export gives kept and given back, both
  kinds as `Val::Func` (and one of another type refused), and function
  values inside records, lists and options both ways.
  `tests/corpus/fn_values.ts` and `tests/corpus/fn_values_async.ts` run
  function values against Node.
- `crates/tsw-host/tests/literal_types.rs`: on wasmi and on wasmtime, string
  unions (two names for the same members, a union written in place taking the
  named union's type, union values meeting strings in `+`, orderings,
  conditionals and `??`, an array of union values joined after `map`), the
  element type of `T[] | null` and `reduce` starts, integers written in hex,
  octal and binary, the smallest `i64` as a literal, and the `decimal` fix.
- `crates/tsw-host/tests/narrowing.rs`: on wasmi and on wasmtime, `x!` on a
  `null`, and a field or an element that a call changed behind a test, stop
  the program at their use as a failed assertion, and the errors for a value
  known to be some literals. `tests/corpus/narrowing.ts` runs conditions,
  `||`, `&&`, `x!`, nullable equality and narrowing against Node, and
  `tests/corpus/constant_tests.ts` tests of module constants.
- `crates/tsw-host/tests/left_out.rs`: on wasmi and on wasmtime, fields and
  arguments that a program leaves out, of host functions, resource methods,
  generic and async ones, with typed closures and from data; unions written in place in
  fields, lists, functions and a generic type both ways; and both in a world's
  declarations and an export's interface.
- `crates/tsw-host/tests/declarations.rs`: on wasmi and on wasmtime,
  destructuring a narrowed union and an awaited record, the readonly error on
  a destructured field, constructor defaults, the parameters a constructor,
  a host function and a host function type refuse, a readonly default
  refused where it is declared, a namespace name taken by a type, and a
  constructor that reads a field before setting it.
- `crates/tsw-host/tests/object_types.rs`: on wasmi and on wasmtime, unions
  told apart by `type` or by a boolean `ok` both ways, their declarations read
  back, one with another tag not linking, an object with more fields given to
  the host, and one used under two types by a kept function.
  `tests/corpus/object_*.ts` run object types against Node.
- `crates/tsw/tests/missing_values.rs`: the errors for values that may be
  missing, each with its rule and what its fix gives: `=== null` and
  `undefined` on one, one meeting `null`, a `?` where nothing is missing, a
  spread that may leave a field out, an assignment that never sets and a
  condition on a number or a string that may be missing.
  `crates/tsw-host/tests/optional.rs`: on wasmi and on wasmtime, records with
  `?:` fields and a parameter with `?` crossing both ways as `option<T>`,
  after an `await` and in a kept function. `tests/corpus/optional_*.ts` and
  `tests/corpus/assign_when.ts` run them, `??=`, `||=` and `&&=` against Node.
- `crates/tsw/tests/errors.rs`: the errors for `throw`, `catch`,
  `instanceof`, classes that extend `Error`, `super`, `never` and what is
  known after a `try`. `crates/tsw-host/tests/errors.rs`: on wasmi and on
  wasmtime, an error that nothing catches reaches the host with its name, its
  message, its place and its call stack, from a plain call, an async one, a
  callback and a kept function, one thrown again keeps its place, and a stop
  is not caught. `crates/tsw-host/tests/refusals.rs`: a host function that
  refuses, for every kind of result, as a value, a resource method, a host's
  own function and an async call now and later; an error of the program that
  passes through the host as it is, or that the host handles, keeps for the
  same call or a later one; and a host that fails, which nothing catches.
  `tests/corpus/errors_*.ts` run errors against Node.
- `crates/tsw-host/tests/constants.rs`: on wasmi and on wasmtime, module
  constants given to the host, read by a kept function after compactions, and
  read a million times within a small memory limit.
  `tests/corpus/constants_held.ts` and `tests/corpus/as_const*.ts` run
  constants and `as const` against Node.
- `crates/tsw-host/tests/math.rs`: on wasmi and on wasmtime, every function
  of `lib/math.ts` over random numbers and the edges of `f64` against the
  crate `libm`, bit for bit, or one last digit apart for `cbrt`, `cos`,
  `hypot`, `sin` and `tan`. `crates/tsw-host/tests/number_text.rs`:
  `toExponential`, `toPrecision` and `toString` in a base against the exact
  digits, and a count out of range stopping the program.
  `tests/corpus/math.ts` and `tests/corpus/number_text.ts` run them against
  Node, the results of `Math` cut to 12 digits.
- `crates/tsw-host/tests/high_memory.rs`: ignored by default, since it grows
  guest memory to about 3.5 GiB; `cargo test --release -p tsw-host --test
  high_memory -- --ignored --test-threads=1` runs it. On each engine it keeps
  functions in held blocks past 2 GiB, runs them, keeps more from inside
  them, waits on an async call and compacts into memory past 2 GiB.
- Fuzzing, from `fuzz/` with a nightly toolchain:
  `cargo +nightly fuzz run check` feeds arbitrary text to the compiler and
  fails on a panic; `cargo +nightly fuzz run files` does the same with text
  cut into files at each NUL byte; `cargo +nightly fuzz run differential` turns the input
  bytes into a random program and fails on a difference from Node. A random
  regular expression that Node does not finish in five seconds is not compared
  (`Checker::skipping_slow`).

The Node side follows the language, not JavaScript: values of every integer
type are BigInt, `+ - *`, unary `-`, `<<` and `idiv` trap outside the
type's range, an `f32` is a Number rounded with `Math.fround` after each
operation and written with the fewest digits that read back as it, a BigInt
becomes a Number only where `Output::turned` says so and traps past 2^53,
mixing two number types anywhere else is an error, and an index write out of range traps.
A program's `Error` is a class of its own there, so its `catch` sees only
errors the program throws and a trap passes through every `catch` and
`finally`. The test host is defined twice,
in `crates/harness/src/oracle.mjs` and `crates/harness/src/wasm.rs`, and both
must change together: `getNum`, `loadNum`, `askNum` and `askLater`, which
refuse one number in five, `refuseNum` and `refuseLater`, which refuse every
one, `getRate`, `fetchRate`, the
resources `Item` (`getItem`, `loadItem`), `Order` (`getOrder`, `fetchOrder`)
and `Customer` (`getCustomer`, `fetchCustomer`), the generic resource
`Cell<T>` (`cell<T>`, `get`, `set`; `wasm.rs` registers `T` = `i64`, `f64`
and `boolean`, imported as `cell<i64>`, `[method]Cell<i64>.get` and so
on, and any other `T` from the module's `Output::interface`, holding a copy),
the hosts of records and lists in `crates/harness/src/wasm/shaped.rs`
(`point`, `rows`, `loadRows`, `total`, `half`, `orZero`, `many`, `echoRows`,
and `applyAt` and `specOf`, which run the function they get), and the hosts that take a function: `applyNow`, `applyItem`, `applyText`
and the method `Item.apply` run it during the call; `later`, `laterWith`,
`laterText`, `laterVoid`, `laterHear` and the method `Item.onSold` (which
returns its item) keep it, and after a sync call both hosts run the kept
functions, oldest first, and the results are compared. `applyText` and
`laterHear` pass the function each of the strings `"가나 abc"` and `""`, which
the wasm host writes with `cabi_realloc` and passes as a pointer and a length.
In `wasm.rs`, the hosts run a function through the module's `[call]<type>`
export, kept functions are held with `__hold`, each by its handle, a waiting
call that handed functions over is held with them and thawed (`__thaw`)
before it is packed, the free memory is
filled with a different byte before each later run, every third later run is
followed by `__compact` with the handles still queued, and the test ends with
`__compact(0, 0)`, which must empty the held area. The test host gives the
program no function values: its `[call-host]` imports refuse, and
`crates/tsw-host/tests/host_fn_values.rs` covers those. A later run may use only the
resource handles that `__hold` or `__compact` reported with `__keep`, or that
the run got itself.

## License

MIT or Apache-2.0, at your option: [`LICENSE-MIT`](LICENSE-MIT),
[`LICENSE-APACHE`](LICENSE-APACHE).
