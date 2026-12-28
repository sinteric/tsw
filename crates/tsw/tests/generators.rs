fn errors(src: &str) -> Vec<String> {
    let Err(e) = tsw::compile(src) else {
        return vec![];
    };
    e.all()
        .map(|e| format!("{}:{} {}", e.line, e.col, e.rule.unwrap_or("-")))
        .collect()
}

fn message(src: &str) -> String {
    tsw::compile(src).err().expect("the program is refused").msg
}

fn fixed(src: &str) -> String {
    let e = tsw::compile(src).err().expect("the program is refused");
    let fix = e.fix.expect("the error has a fix");
    fix.apply(src).expect("the fix is inside the text")
}

const ONE: &str = "function* one(): Generator<i64> {
  yield 1;
}
";

fn with_one(rest: &str) -> String {
    format!("{ONE}{rest}")
}

#[test]
fn the_type_of_a_generator_says_what_it_gives() {
    let src = "function* a(): i64 { yield 1; }
function* b(): IterableIterator<i64> { yield 1; }
function* c(): Generator<i64, void, unknown> { yield 1; }
";
    assert_eq!(
        errors(src),
        [
            "1:16 generator-type",
            "2:16 generator-type",
            "3:16 generator-type",
        ]
    );
    let src = "function* a(): Generator<i64> { yield \"a\"; }
function* b() {}
function* c() { yield []; }
export function run(): i64 {
  return [...b()].length + [...c()].length;
}
";
    assert_eq!(
        errors(src),
        [
            "1:39 type-mismatch",
            "2:1 write-types",
            "3:1 typed-empty-array"
        ]
    );
    for ty in ["i64", "IterableIterator<i64>", "Generator<i64, void, void>"] {
        let src = format!("function* a(): {ty} {{ yield 1; }}\n");
        assert_eq!(
            fixed(&src),
            "function* a(): Generator<i64> { yield 1; }\n",
            "{ty}"
        );
    }
}

#[test]
fn a_generator_only_gives() {
    let src = "function* a(): Generator<i64> { const x = yield 1; }
function* b(): Generator<i64> { yield; }
function* c(): Generator<i64> { yield 1; return 2; }
function* d(): Generator<i64> { return; }
";
    assert_eq!(
        errors(src),
        ["1:43 yield-alone", "2:33 yield-alone", "3:49 yield-alone"]
    );
    let src = "async function* a() { yield 1; }\n";
    assert_eq!(errors(src), ["1:1 no-async-generator"]);
}

#[test]
fn a_generator_is_a_function_or_a_method_of_a_class() {
    let src = "function take(f: () => Generator<i64>): i64 {
  return [...f()].length;
}
export function a(): i64 {
  const f = function* (): Generator<i64> { yield 1; };
  return 1;
}
export function b(): i64 {
  return take(function* () { yield 1; });
}
export function c(): i64 {
  const o = { *items(): Generator<i64> { yield 1; } };
  return 1;
}
";
    assert_eq!(
        errors(src),
        [
            "5:13 generator-has-a-name",
            "9:15 generator-has-a-name",
            "12:15 generator-has-a-name",
        ]
    );
    let src = "class A { *[Symbol.asyncIterator](): Generator<i64> { yield 1; } }\n";
    assert_eq!(errors(src), ["1:11 plain-members"]);
    assert!(message(src).contains("`*items()`"));
}

#[test]
fn a_finally_does_not_give_values() {
    let src = "function* one(xs: i64[]): Generator<i64> {
  try {
    yield 1;
  } catch {
    yield 2;
  } finally {
    yield 3;
    yield* xs;
    xs.push(4);
  }
}
";
    assert_eq!(errors(src), ["7:5 finally-goes-on", "8:5 finally-goes-on"]);
}

#[test]
fn a_generator_that_nothing_goes_over_is_refused() {
    let src = with_one("export function run(): i64 {\n  one();\n  return 1;\n}\n");
    assert_eq!(errors(&src), ["5:3 statement-does-something"]);
}

#[test]
fn a_function_that_runs_later_does_not_go_on_with_a_generator_or_a_walk() {
    let held = "declare function later(f: () => void): void;
declare function say(n: i64): void;
function take(g: Generator<i64>): i64 {
  return [...g].length;
}
export function run(): void {
  const g = one();
  const keys = new Map([[1, 2]]).keys();
  later(() => {
    g.next();
  });
  later(() => {
    for (const x of g) {
      say(x);
    }
  });
  later(() => {
    say(take(g));
  });
  later(() => {
    say([...keys].length);
  });
}
";
    assert_eq!(
        errors(&with_one(held)),
        [
            "13:5 no-change-captured",
            "16:21 no-change-captured",
            "21:14 kept-reads-only",
            "24:13 no-change-captured",
        ]
    );
    let made = held
        .replace("g.next()", "one().next()")
        .replace("of g)", "of one())")
        .replace("take(g)", "take(one())")
        .replace("[...keys]", "[...one()]");
    assert_eq!(errors(&with_one(&made)), [""; 0]);
}

#[test]
fn a_generator_stays_in_the_program() {
    let taken = "declare function send(g: Generator<i64>): void;\n";
    assert_eq!(errors(taken), ["1:23 stays-in-program"]);
    let given = "export function* run(): Generator<i64> { yield 1; }\n";
    assert_eq!(errors(given), ["1:18 stays-in-program"]);
    let Err(e) = tsw::compile(given) else {
        panic!("compiles");
    };
    let fixed = e.fix.as_ref().and_then(|fix| fix.apply(given));
    assert_eq!(
        fixed.as_deref(),
        Some("function* run(): Generator<i64> { yield 1; }\n")
    );
}

#[test]
fn a_generator_goes_where_its_values_are_taken_as_they_are_stored() {
    let src = "type Short = { n: i64 };
type Long = { n: i64; name: string };
type Fixed = { readonly n: i64 };
function* longs(): Generator<Long> {
  yield { n: 1, name: \"x\" };
}
function* shorts(): Generator<Short> {
  yield* longs();
}
function* fixed(): Generator<Fixed> {
  yield* longs();
}
function all(g: Generator<Short | null>): i64 {
  return [...g].length;
}
export function run(): i64 {
  return all(longs()) + all(shorts());
}
";
    assert_eq!(errors(src), [""; 0]);
    let src = src.replace("all(shorts())", "all(fixed())");
    assert_eq!(errors(&src), ["17:29 type-mismatch"]);
    let src = "function* one(): Generator<i64> {
  yield 1;
}
function maybe(g: Generator<i64 | null>): i64 {
  return [...g].length;
}
export function run(): i64 {
  return maybe(one());
}
";
    assert_eq!(errors(src), ["8:16 type-mismatch"]);
}

#[test]
fn a_program_without_generators_holds_none_of_their_parts() {
    let plain = "export function run(n: i64): i64 {\n  return n;\n}\n";
    let named = "const yielded = 1;\nexport function run(n: i64): i64 {\n  return n;\n}\n";
    let size = |src: &str| tsw::compile(src).expect("compiles").wasm.len();
    assert_eq!(size(plain), size(named));
}

#[test]
fn an_export_reaches_the_hosts_of_the_generators_it_makes() {
    let src = "declare function say(n: i64): void;
function* quiet(n: i64): Generator<i64> {
  yield n;
}
function* loud(n: i64): Generator<i64> {
  say(n);
  yield* quiet(n);
}
function sum(g: Generator<i64>): i64 {
  let all = 0;
  for (const x of g) {
    all += x;
  }
  return all;
}
export function a(n: i64): i64 {
  return sum(quiet(n));
}
export function b(n: i64): i64 {
  return sum(loud(n));
}
";
    let out = tsw::compile(src).expect("compiles");
    let hosts: Vec<_> = out.interface.exports.iter().map(|x| &x.hosts[..]).collect();
    assert_eq!(hosts, [&[] as &[String], &["say".to_owned()]]);
}
