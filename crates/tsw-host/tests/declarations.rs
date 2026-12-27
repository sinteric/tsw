use tsw_host::{Answer, Cx, Engine, Error, Host, Run, Ticket};

fn build(src: &str) -> tsw::Output {
    tsw::compile(src).unwrap_or_else(|e| panic!("compile: {e}\n{src}"))
}

fn refused(src: &str) -> tsw::CompileError {
    match tsw::compile(src) {
        Ok(_) => panic!("compiled, but should be refused:\n{src}"),
        Err(e) => e,
    }
}

fn int(src: &str, want: i64) {
    let out = build(src);
    for e in Engine::ALL {
        let mut p = Host::<()>::new(*e)
            .instantiate(&out, ())
            .expect("instantiates");
        assert_eq!(
            p.call::<(), i64>("run", ()).expect("runs"),
            want,
            "{e:?}: {src}"
        );
    }
}

#[derive(Default)]
struct Calls {
    pending: Vec<Ticket>,
}

fn later(cx: &mut Cx<'_, Calls>) -> Answer<i64> {
    let t = cx.defer();
    cx.data_mut().pending.push(t);
    Answer::Later(t)
}

fn run_async(e: Engine, out: &tsw::Output) -> i64 {
    let mut h = Host::<Calls>::new(e);
    for name in ["f", "g"] {
        h.func_async(
            name,
            |cx: &mut Cx<'_, Calls>| -> Result<Answer<i64>, Error> { Ok(later(cx)) },
        );
    }
    let mut p = h.instantiate(out, Calls::default()).expect("instantiates");
    let mut run = p.call_async::<(), i64>("run", ()).expect("starts");
    for _ in 0..10 {
        match run {
            Run::Done(v) => return v,
            Run::Waiting(task) => {
                let v: i64 = if task.waits()[0].import() == "f" {
                    10
                } else {
                    100
                };
                p.data_mut().pending.clear();
                run = p
                    .complete(task.waits()[0].ticket(), task, v)
                    .expect("completes");
            }
        }
    }
    panic!("{e:?}: more than 10 waits");
}

#[test]
fn a_narrowed_union_is_destructured() {
    int(
        "type Shape = { kind: \"c\"; r: i64 } | { kind: \"s\"; w: i64 };\nfunction area(s: Shape): i64 {\n  if (s.kind === \"c\") {\n    const { r } = s;\n    return r;\n  }\n  return 0;\n}\nexport function run(): i64 {\n  return area({ kind: \"c\", r: 4 }) + area({ kind: \"s\", w: 9 });\n}\n",
        4,
    );
}

#[test]
fn a_readonly_field_from_a_pattern_has_no_fix_on_the_whole_value() {
    let e = refused(
        "type P = { x: i64; tags: i64[] };\nconst BOX: P = { x: 1, tags: [1] };\nexport function run(): i64 {\n  const { tags } = BOX;\n  tags.push(1);\n  return tags.length;\n}\n",
    );
    assert_eq!(e.rule, Some("readonly-no-change"), "{e}");
    assert!(e.fix.is_none(), "{e}");
}

#[test]
fn an_awaited_record_is_destructured() {
    let out = build(
        "declare function f(): Promise<i64>;\ndeclare function g(): Promise<i64>;\ntype P = { x: i64; y: i64 };\nasync function load(): Promise<P> {\n  const a = await f();\n  return { x: a, y: 2 };\n}\nexport async function run(): Promise<i64> {\n  const { x, y } = await load();\n  const b = await g();\n  return x * 1000 + y * 10 + b;\n}\n",
    );
    for e in Engine::ALL {
        assert_eq!(run_async(*e, &out), 10120, "{e:?}");
    }
}

#[test]
fn a_constructor_fills_in_its_defaults() {
    int(
        "class C {\n  n: i64;\n  constructor(x: i64, y: i64 = 5) {\n    this.n = x * 100 + y;\n  }\n}\nexport function run(): i64 {\n  return new C(1).n + new C(2, 7).n;\n}\n",
        105 + 207,
    );
}

#[test]
fn a_constructor_takes_an_optional_parameter_and_a_rest() {
    int(
        "class C {\n  n: i64;\n  constructor(x?: i64) {\n    this.n = x ?? 1;\n  }\n}\nexport function run(): i64 {\n  return new C(3).n * 10 + new C().n;\n}\n",
        31,
    );
    int(
        "class C {\n  n: i64;\n  constructor(...xs: i64[]) {\n    this.n = xs.length;\n  }\n}\nexport function run(): i64 {\n  return new C().n * 10 + new C(5, ...[6, 7]).n;\n}\n",
        3,
    );
}

#[test]
fn a_host_function_has_plain_parameters() {
    for (src, want) in [
        ("declare function h(x: i64 = 3): i64;\n", "write `?`"),
        (
            "declare function h(...xs: i64[]): i64;\n",
            "a fixed number of values",
        ),
        (
            "declare function h(this: i64, x: i64): i64;\n",
            "`this` parameters",
        ),
        (
            "declare function h(cb: (x?: i64) => i64): i64;\n",
            "(a: T, b: U) => R",
        ),
        (
            "declare function h(cb: (x: i64 = 1) => i64): i64;\n",
            "(a: T, b: U) => R",
        ),
        (
            "declare function h(x?: i64 | null): i64;\n",
            "write `x?: T`",
        ),
        (
            "declare namespace app {\n  function h(x: i64 = 1): i64;\n}\n",
            "write `?`",
        ),
    ] {
        let e = refused(&format!(
            "{src}export function run(): i64 {{\n  return 0;\n}}\n"
        ));
        assert!(e.msg.contains(want), "{src}: {e}");
    }
}

#[test]
fn a_mutable_default_from_a_constant_is_refused_where_it_is_declared() {
    let src = "const BASE: i64[] = [1, 2];\nfunction g(xs: i64[] = BASE): i64 {\n  xs.push(3);\n  return xs.length;\n}\nexport function run(): i64 {\n  return g([5]);\n}\n";
    let e = refused(src);
    assert_eq!(e.rule, Some("readonly-value"), "{e}");
    assert_eq!(e.line, 2, "{e}");
    let fixed = e.fix.expect("a fix").apply(src).expect("the fix applies");
    int(&fixed.replace("g([5])", "g([5]) * 10 + g()"), 23);
}

#[test]
fn a_namespace_name_is_not_also_a_type() {
    let space = "declare namespace app {\n  function scale(k: i64): i64;\n}\n";
    let body = "export function run(): i64 {\n  return app.scale(2);\n}\n";
    for other in [
        "type app = { a: i64 };\n",
        "class app {\n  a: i64 = 0;\n}\n",
        "interface app {\n  a: i64;\n}\n",
        "type app<T> = { a: T };\n",
    ] {
        for src in [
            format!("{other}{space}{body}"),
            format!("{space}{other}{body}"),
        ] {
            let e = refused(&src);
            assert!(e.msg.contains("`app` is already defined"), "{src}: {e}");
        }
    }
}

#[test]
fn a_field_is_set_before_the_constructor_reads_it() {
    for (body, col) in [
        ("    this.s += \"a\";\n", 5),
        (
            "    const k = this.s.length;\n    this.s = \"hi\";\n    this.n = k;\n",
            15,
        ),
        ("    this.s = this.s + \"a\";\n", 14),
    ] {
        let src = format!(
            "class C {{\n  s: string;\n  n: i64 = 0;\n  constructor() {{\n{body}  }}\n}}\nexport function run(): i64 {{\n  return new C().n;\n}}\n"
        );
        let e = refused(&src);
        assert_eq!(e.rule, Some("field-set-before-read"), "{src}: {e}");
        assert_eq!((e.line, e.col), (5, col), "{src}: {e}");
    }
    int(
        "class C {\n  s: string;\n  t: string = \"x\";\n  n: i64;\n  constructor() {\n    this.s = this.t;\n    this.s += \"yz\";\n    this.n = this.s.length;\n  }\n}\nexport function run(): i64 {\n  return new C().n;\n}\n",
        3,
    );
    for body in [
        "    this.n = (this).s.length;\n    this.s = \"hi\";\n",
        "    const self = this;\n    this.n = self.s.length;\n    this.s = \"hi\";\n",
        "    const { s } = this;\n    this.n = s.length;\n    this.s = \"hi\";\n",
        "    this.n = this.len();\n    this.s = \"hi\";\n",
        "    const g = (): i64 => this.s.length;\n    this.n = g();\n    this.s = \"hi\";\n",
    ] {
        let src = format!(
            "class C {{\n  s: string;\n  n: i64 = 0;\n  constructor() {{\n{body}  }}\n  len(): i64 {{\n    return this.s.length;\n  }}\n}}\nexport function run(): i64 {{\n  return new C().n;\n}}\n"
        );
        let e = refused(&src);
        assert_eq!(e.rule, Some("field-set-before-read"), "{src}: {e}");
    }
    let e = refused(
        "class C {\n  a: string = this.b;\n  b: string = \"hi\";\n}\nexport function run(): i64 {\n  return new C().a.length;\n}\n",
    );
    assert_eq!(e.rule, Some("field-set-before-read"), "{e}");
    int(
        "class C {\n  a: string = \"hi\";\n  b: i64 = this.a.length;\n  s: string;\n  n: i64 = 0;\n  constructor() {\n    this.s = this.a;\n    this.n = this.len() + this.b;\n  }\n  len(): i64 {\n    return this.s.length;\n  }\n}\nexport function run(): i64 {\n  return new C().n;\n}\n",
        4,
    );
}

#[test]
fn a_function_without_a_body_and_an_if_that_ends_at_once_are_refused() {
    let host =
        "function getNum(id: i64): i64;\nexport function run(): i64 {\n  return getNum(1);\n}\n";
    let e = refused(host);
    assert_eq!((e.rule, e.line), (Some("valid-syntax"), 1), "{e}");
    let fixed = e.fix.expect("a fix").apply(host).expect("applies");
    assert_eq!(fixed, format!("declare {host}"));
    build(&fixed);
    let e = refused("export function run(): i64;\n");
    assert_eq!((e.rule, e.fix.is_none()), (Some("valid-syntax"), true));
    let e = refused(
        "export function run(n: i64): i64 {\n  if (n > 0); {\n    return 1;\n  }\n  return 0;\n}\n",
    );
    assert_eq!((e.rule, e.line), (Some("valid-syntax"), 2), "{e}");
}
