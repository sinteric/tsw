use tsw::{CompileError, compile};

fn first(src: &str) -> CompileError {
    match compile(src) {
        Err(e) => e,
        Ok(_) => panic!("compiled: {src}"),
    }
}

fn refused(rule: &str, cases: &[(&str, &str)]) {
    for (src, says) in cases {
        let e = first(src);
        assert_eq!(e.rule, Some(rule), "{}: {src}", e.msg);
        assert!(e.msg.contains(says), "{}: {src}", e.msg);
    }
}

fn fixed(src: &str) -> String {
    let e = first(src);
    let fix = e
        .fix
        .unwrap_or_else(|| panic!("no fix for {}: {src}", e.msg));
    fix.apply(src).expect("the fix lies inside the text")
}

fn body(code: &str) -> String {
    format!("export function f(n: i64): string {{ {code} }}")
}

#[test]
fn only_errors_are_thrown() {
    refused(
        "throw-errors-only",
        &[
            (&body("throw \"no\";"), "`throw new Error(\"no\");`"),
            (&body("throw n;"), "this is i64"),
            (&body("throw null;"), "this is null"),
            (
                "function g(e: Error | null): void { throw e; }\nexport function f(): void { g(null); }",
                "check `e !== null` first",
            ),
        ],
    );
    assert_eq!(
        fixed(&body("throw `no ${n}`;")),
        body("throw new Error(`no ${n}`);")
    );
}

#[test]
fn what_is_caught_is_unknown() {
    let caught = |name: &str, code: &str| {
        body(&format!(
            "try {{ return \"a\"; }} catch ({name}) {{ {code} }}"
        ))
    };
    refused(
        "caught-is-unknown",
        &[
            (&caught("e", "return e.message;"), "or write it as text"),
            (&caught("e", "return e.code;"), "test it with `instanceof`"),
            (&caught("{ message }", "return message;"), "name it"),
            (&caught("e: Error", "return e.message;"), "not `Error`"),
            (
                "function g(e: unknown | null): void {}\nexport function f(): void { g(null); }",
                "write `Error | null`",
            ),
        ],
    );
    assert_eq!(
        fixed(&caught("e: any", "return `${e}`;")),
        caught("e: unknown", "return `${e}`;")
    );
    refused(
        "type-mismatch",
        &[(
            &body("const e: unknown = n; return `${e}`;"),
            "`unknown` holds only errors",
        )],
    );
}

const CLASSES: &str = "class A extends Error { readonly code: i64 = 1; private inner: i64 = 2; same(): i64 { return this.inner; } }
class B extends Error {}
class P { x: i64 = 1; }
";

fn with_classes(code: &str) -> String {
    format!("{CLASSES}{code}\nexport function z(): void {{}}")
}

#[test]
fn instanceof_takes_errors() {
    refused(
        "instanceof-classes",
        &[
            (
                &with_classes("function f(a: A): boolean { return a instanceof B; }"),
                "never true: A is not made from B",
            ),
            (
                &with_classes("function f(e: Error): boolean { return e instanceof P; }"),
                "never true: Error is not made from P",
            ),
            (
                &with_classes("function f(p: P): boolean { return p instanceof Error; }"),
                "never true: P is not made from Error",
            ),
        ],
    );
}

#[test]
fn a_class_extends_errors_only() {
    refused(
        "no-extends",
        &[
            (&with_classes("class C extends P {}"), "only `Error`"),
            (
                &with_classes("class C extends D {}\nclass D extends Error {}"),
                "move that class up",
            ),
            (
                &with_classes("class C<T> extends Error { v: T | null = null; }"),
                "type parameters",
            ),
            (
                &with_classes("class C extends A { same(): i64 { return 1; } }"),
                "A already has `same`",
            ),
            (
                &with_classes("class C extends A { same: i64 = 1; }"),
                "A already has a method `same`",
            ),
            (
                &with_classes("class C extends A { inner: i64 = 1; }"),
                "a private field needs a name of its own",
            ),
            (
                &with_classes("class C extends A { message: i64 = 1; }"),
                "`message` is string",
            ),
            (
                &with_classes("class C extends Error { override more: i64 = 1; }"),
                "`override` is for a field",
            ),
        ],
    );
    refused(
        "field-needs-value",
        &[(
            &with_classes("class C extends Error { name: string; }"),
            "drop this line",
        )],
    );
    refused(
        "private-stays-inside",
        &[(
            &with_classes("class C extends A { f(): i64 { return this.inner; } }"),
            "`inner` is private to A",
        )],
    );
    refused(
        "readonly-set-once",
        &[(
            &with_classes("class C extends A { constructor() { super(); this.code = 2; } }"),
            "only in the constructor",
        )],
    );
    refused(
        "one-definition",
        &[("class Error {}", "give this another name")],
    );
}

#[test]
fn super_is_called_once_before_this() {
    let made = |code: &str| {
        format!(
            "class C extends Error {{ n: i64 = 1; constructor(n: i64) {{ {code} }} }}\nexport function f(n: i64): string {{ return new C(n).message; }}"
        )
    };
    refused(
        "super-once",
        &[
            (
                &made("this.n = n; super(\"a\");"),
                "only after `super(...)`",
            ),
            (&made("n;"), "calls `super(...)`"),
            (
                &made("if (n > 1) { super(\"a\"); }"),
                "statement of its own",
            ),
            (&made("super(\"a\"); super(\"b\");"), "called once"),
        ],
    );
}

#[test]
fn a_finally_goes_on_to_its_end() {
    let body = |code: &str| {
        format!(
            "function go(n: i64): void {{ if (n > 1) throw new Error(); }}\n{}",
            body(code)
        )
    };
    let says = "would drop the error";
    refused(
        "finally-goes-on",
        &[
            (&body("try { go(n); } finally { return \"a\"; }"), says),
            (
                &body("while (n > 0) { try { go(n); } finally { break; } } return \"a\";"),
                says,
            ),
            (
                &body(
                    "for (const x of [n]) { try { go(n); } finally { if (x > 1) continue; } } return \"a\";",
                ),
                says,
            ),
            (
                &body("try { go(n); } finally { try { go(n); } finally { go(n); } return \"a\"; }"),
                says,
            ),
        ],
    );
    let made = tsw::compile(&body(
        "let k = 0; try { k = n; } finally { for (const x of [1, 2]) { if (x > n) break; if (x === n) continue; k += x; } switch (n) { case 1: k = 4; break; } k += [k].map((x) => { return x + 1; }).length; } return `${k}`;",
    ));
    assert!(made.is_ok(), "{:?}", made.err().map(|e| e.msg));
}

#[test]
fn never_is_what_a_function_returns() {
    refused(
        "never-in-functions",
        &[
            (
                "type T = { a: never };\nexport function f(): void {}",
                "`never` is only",
            ),
            (&body("const x: never = n; return \"\";"), "`never` is only"),
            (
                "export function f(): never { throw new Error(); }",
                "cannot cross to the host",
            ),
        ],
    );
    refused(
        "every-path-returns",
        &[
            (
                "function g(n: i64): never { if (n > 1) throw new Error(); }\nexport function f(n: i64): void { g(n); }",
                "does not reach its end",
            ),
            (
                &body("try { return \"a\"; } catch {}"),
                "not every path returns",
            ),
        ],
    );
}

#[test]
fn javascript_error_classes_become_error() {
    assert_eq!(
        fixed(&body("throw new SyntaxError(\"a\");")),
        body("throw new Error(\"a\");")
    );
    assert_eq!(
        fixed(&body("return Error(\"a\").message;")),
        body("return new Error(\"a\").message;")
    );
}

#[test]
fn facts_after_a_try_hold_on_every_way_there() {
    refused(
        "index-is-nullable",
        &[
            (
                "function g(n: i64): i64 | null { return n > 1 ? n : null; }\nexport function f(n: i64): i64 { let x: i64 | null = 5; try { x = g(n); x = 3; } catch { return x; } return x; }",
                "i64 | null",
            ),
            (
                "export function f(): i64 { let x: i64 | null = 4; while (true) { try { break; } finally { x = null; } } return x; }",
                "i64 | null",
            ),
        ],
    );
}
