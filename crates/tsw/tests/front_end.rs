use std::collections::HashMap;

fn error_of(src: &str) -> tsw::CompileError {
    match tsw::compile(src) {
        Ok(_) => panic!("expected an error for:\n{src}"),
        Err(e) => e,
    }
}

fn output_of(src: &str) -> tsw::Output {
    tsw::compile(src).unwrap_or_else(|e| panic!("{e}\n{src}"))
}

fn files(entry: &str, src: &str) -> Result<tsw::Output, tsw::CompileError> {
    let m: HashMap<String, String> = [(entry.to_owned(), src.to_owned())].into();
    tsw::compile_files(entry, &|p: &str| m.get(p).cloned())
}

#[test]
fn a_constructor_without_a_body_is_an_error() {
    let e = error_of(
        "class C { n: i64 = 0; constructor(); constructor() {} }\nexport function f(): i64 { return new C().n; }\n",
    );
    assert!(e.msg.contains("one constructor, with a body"), "{e}");
    assert_eq!((e.line, e.col), (1, 23));
}

#[test]
fn compile_files_holds_the_nesting_limits() {
    let n = 100_000;
    let src = format!(
        "export function f(): i64 {{ return {}1{}; }}\n",
        "(".repeat(n),
        ")".repeat(n)
    );
    let one = error_of(&src);
    let Err(many) = files("main.ts", &src) else {
        panic!("expected an error")
    };
    assert_eq!(many.msg, one.msg);
    assert_eq!((many.line, many.col), (one.line, one.col));
    assert_eq!(many.file.as_deref(), Some("main.ts"));
}

#[test]
fn literal_sets_keep_their_members_across_passes() {
    let src = r#"
function id<T>(x: T): T { return x; }
function len(s: string): i64 { return s.length; }
function g(flag: boolean): i64 {
  const r = flag ? ([id<"x" | "y">("x"), "y"].length > 1 ? 1 : 2) : len(id<"a" | "b">("a"));
  return r;
}
export function f(flag: boolean): i64 { return g(flag); }
"#;
    output_of(src);
    let merged = r#"
function id<T>(x: T): T { return x; }
function len(s: string): i64 { return s.length; }
function g(flag: boolean, p: "m" | "n", q: "n" | "o"): i64 {
  const r = flag ? (p === q ? 1 : 2) : len(id<"a" | "b">("a"));
  const k = flag ? id<"a" | "b">("a") : id<"a" | "b">("b");
  switch (k) { case "a": return r; case "b": return r + 1; }
}
export function f(flag: boolean): i64 { return g(flag, "n", "n"); }
"#;
    output_of(merged);
}

#[test]
fn a_retried_reduce_leaves_no_trap_site() {
    let src = "export function run(xs: f64[]): f64 {\n  const s = xs.reduce((a, x) => { const k = a * 2; return k + x; }, 0);\n  return s;\n}\n";
    let o = output_of(src);
    let overflow = o
        .sites
        .iter()
        .filter(|s| s.kind == tsw::TrapKind::Overflow)
        .map(|s| &src[s.start..s.end])
        .collect::<Vec<_>>();
    assert!(overflow.is_empty(), "{overflow:?}");
    let int = src.replace("f64", "i64");
    let o = output_of(&int);
    assert!(
        o.sites
            .iter()
            .any(|s| s.kind == tsw::TrapKind::Overflow && &int[s.start..s.end] == "a * 2")
    );
}

#[test]
fn a_fix_outside_the_text_does_not_apply() {
    let fix = |start: usize, end: usize| tsw::Fix {
        start,
        end,
        line: 1,
        col: 1,
        text: "x".to_owned(),
    };
    assert_eq!(fix(1, 2).apply("é"), None);
    assert_eq!(fix(0, 100).apply("ab"), None);
    assert_eq!(fix(2, 1).apply("abc"), None);
    assert_eq!(fix(0, 2).apply("é!").as_deref(), Some("x!"));
    assert_eq!(fix(1, 1).apply("ab").as_deref(), Some("axb"));
}

#[test]
fn a_name_declared_twice_is_reported_where_it_is() {
    let src = "export function f(): i64 {\n  let a = 1;\n  let a = 2;\n  return a;\n}\n";
    let one = error_of(src);
    assert!(one.msg.starts_with("semantic:"), "{one}");
    let Err(many) = files("main.ts", src) else {
        panic!("expected an error")
    };
    assert_eq!((one.line, one.col), (many.line, many.col));
    assert_eq!(one.line, 2);
}

#[test]
fn a_value_named_like_the_library_hides_it() {
    let run = |body: &str| format!("export function run(n: i64): i64 {{\n  {body}\n}}\n");
    let refused = |src: &str| error_of(src).msg;
    for name in ["Math", "Infinity", "NaN", "Map"] {
        let value = match name {
            "Math" => "Math.PI * 2",
            "Map" => "new Map<string, i64>()",
            n => n,
        };
        let src = format!("const {name} = {value};\n{}", run("return n;"));
        assert_eq!(refused(&src), format!("`{name}` cannot use itself"));
    }
    let below = format!("const A = Math.PI;\nconst Math = 3;\n{}", run("return n;"));
    assert!(refused(&below).starts_with("`Math` is declared further down"));
    for body in [
        "const Map = 3; return new Map<string, i64>().size + Map;",
        "const Error = 3; throw new Error(\"a\");",
        "const Array = 3; return new Array(3).fill(0).length;",
        "const P = 3; return new P().x;",
    ] {
        let src = format!("class P {{ x: i64 = 1; }}\n{}", run(body));
        assert!(
            refused(&src).contains("is a value here, not a class"),
            "{body}"
        );
    }
    let kept = format!(
        "const Math = 3;\n{}",
        run("return Number.isInteger(1.5) ? n : Math;")
    );
    assert!(tsw::compile(&kept).is_ok());
}

#[test]
fn a_body_with_an_error_that_others_wait_for_is_refused() {
    let src = "export class LruCache<K, V> {
  private misses = 0;
  constructor(private readonly capacity: number, private readonly onEvict?: (key: K, value: V) => void) {
  }
  get hitRate(): number {
    const total = this.hits + this.misses;
  }
  get(key: K): V | undefined {
    if (this.entries.size > this.capacity) {
      if (oldest) {
      }
    }
  }
}
function memoize<A, R>(fn: (arg: A) => R): (arg: A) => R {
  const cache = new LruCache<A, { value: R }>(100);
  return (arg) => {
    const hit = cache.get(arg);
    const value = fn(arg);
  };
}
export function demo(n: number): number {
  const c = new LruCache<string, number>(2, (k) => evicted.push(k));
}
";
    let Err(e) = tsw::compile(src) else {
        panic!("the program is refused");
    };
    assert_eq!((e.line, e.rule), (8, Some("no-undefined")));
}
