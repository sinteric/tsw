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

fn in_run(before: &str, body: &str) -> String {
    format!("{before}\nexport function run(n: i64): i64 {{\n{body}\n}}\n")
}

fn refused(cases: &[(&str, &str, &[&str])]) {
    for (before, body, want) in cases {
        assert_eq!(errors(&in_run(before, body)), *want, "{before}\n{body}");
    }
}

#[test]
fn a_variable_is_read_only_after_every_way_sets_it() {
    refused(&[
        ("", "let x: i64;\nreturn x;", &["4:8 set-before-read"]),
        (
            "",
            "let x: i64;\nx += 1;\nreturn x;",
            &["4:1 set-before-read"],
        ),
        ("", "let x: i64;\nx++;\nreturn x;", &["4:1 set-before-read"]),
        (
            "",
            "let x: i64 | null;\nx ??= 1;\nreturn x;",
            &["4:1 set-before-read", "5:8 set-before-read"],
        ),
        (
            "",
            "let x: i64;\nwhile (n > 0) { x = n; n -= 1; }\nreturn x;",
            &["5:8 set-before-read"],
        ),
        (
            "",
            "let x: i64;\nfor (let i = 0; i < n; i++) { if (i > 0) x += 1; x = i; }\nreturn 1;",
            &["4:42 set-before-read"],
        ),
        (
            "",
            "for (let i = 0; i < n; i++) { let x: i64; if (i > 0) return x; x = i; }\nreturn 1;",
            &["3:61 set-before-read"],
        ),
        (
            "",
            "let x: i64;\nswitch (n) { case 1: x = 1; break; case 2: x = 2; }\nreturn x;",
            &["5:8 set-before-read"],
        ),
        (
            "",
            "let x: i64;\ntry { if (n > 1) throw new Error(\"a\"); x = 1; } catch {}\nreturn x;",
            &["5:8 set-before-read"],
        ),
        (
            "",
            "let x: i64;\nout: { if (n > 1) break out; x = 1; }\nreturn x;",
            &["5:8 set-before-read"],
        ),
    ]);
    let ok = [
        "let x: i64;\ntry { x = n; } finally { n = 0; }\nreturn x;",
        "let x: i64;\ntry { n = 0; } finally { x = n; }\nreturn x;",
        "let x: i64;\nif (n > 1) { x = 1; } else { throw new Error(\"a\"); }\nreturn x;",
        "let x: i64;\nwhile (true) { x = n; if (x > 0) break; n += 1; }\nreturn x;",
        "let x: i64;\ndo { x = n; n -= 1; } while (x > 0);\nreturn x;",
        "let x: i64, y: i64;\n[x, y] = [n, 1];\nreturn x + y;",
        "let x: i64;\nfor (x = 0; x < n; x++) {}\nreturn x;",
    ];
    for body in ok {
        assert_eq!(errors(&in_run("", body)), [""; 0], "{body}");
    }
}

#[test]
fn a_function_reads_a_variable_set_before_it_was_made() {
    refused(&[
        (
            "",
            "let x: i64;\nconst g = () => x;\nx = n;\nreturn g();",
            &["4:17 set-before-read"],
        ),
        (
            "",
            "let x: i64;\nconst g = () => { x = n; };\ng();\nreturn x;",
            &["6:8 set-before-read"],
        ),
        (
            "",
            "let x: i64;\nconst g = () => { if (n > 0) x = n; return x; };\nreturn g();",
            &["4:44 set-before-read"],
        ),
        (
            "declare function later(f: () => i64): void;",
            "let x: i64;\nlater(() => x);\nx = 1;\nreturn x;",
            &["4:13 capture-const"],
        ),
    ]);
    let ok = [
        "let x: i64;\nx = n;\nconst g = () => x;\nreturn g();",
        "let x: i64;\nconst g = () => { x = n; return x; };\nreturn g();",
        "let x: i64;\nx = n;\nlet g: (k: i64) => i64;\ng = (k) => k * x;\nreturn g(2);",
    ];
    for body in ok {
        assert_eq!(errors(&in_run("", body)), [""; 0], "{body}");
    }
}

#[test]
fn a_function_declaration_reads_what_is_set_before_its_first_call() {
    let ok = [
        "let x: i64;\nx = n;\nfunction g(): i64 { return x; }\nreturn g();",
        "let x: i64;\nfunction g(): i64 { return x; }\nx = n;\nreturn g();",
        "let x: i64;\nx = n;\nreturn g();\nfunction g(): i64 { return x; }",
        "let x: i64;\nif (n > 2) { x = 2; } else { x = 3; }\nfunction g(k: i64): i64 { return k > 0 ? g(k - 1) : x; }\nreturn g(n);",
        "let x: i64;\nfunction g(): i64 { return h(); }\nfunction h(): i64 { return x; }\nx = n;\nreturn g();",
        "let x: i64;\nx = n;\nreturn g(x);\nfunction g<T>(v: T): T { return x > 1 ? v : v; }",
        "let x: i64;\nif (n > 5) { return 1; function g(): i64 { return x; } }\nx = 2;\nreturn x;",
    ];
    for body in ok {
        assert_eq!(errors(&in_run("", body)), [""; 0], "{body}");
    }
    refused(&[
        (
            "",
            "let x: i64;\nconst w = g();\nx = n;\nfunction g(): i64 { return h(); }\nfunction h(): i64 { return x; }\nreturn w;",
            &["7:28 set-before-read"],
        ),
        (
            "",
            "let x: i64;\nreturn 1;\nfunction g(): i64 { return x; }",
            &["5:28 set-before-read"],
        ),
        (
            "declare function find(): string | null;",
            "const u = find();\nif (u === null) return 0;\nfunction g(k: i64): i64 { return k > 0 ? g(k - 1) : u.length; }\nreturn g(1);",
            &["5:53 index-is-nullable"],
        ),
    ]);
}

#[test]
fn a_variable_set_later_has_its_type() {
    refused(&[
        ("", "let x;\nx = n;\nreturn x;", &["3:5 write-types"]),
        (
            "",
            "let x: i64;\nx = \"a\";\nreturn x;",
            &["4:5 type-mismatch"],
        ),
    ]);
    assert_eq!(
        message(&in_run("", "let x;\nreturn 1;")),
        "a variable that gets its value later needs its type: `let x: T;`"
    );
}

#[test]
fn a_parameter_changes_and_what_else_keeps_its_value_does_not() {
    refused(&[
        (
            "",
            "const x = n;\nx += 1;\nreturn x;",
            &["4:1 only-let-changes"],
        ),
        (
            "",
            "try { throw new Error(\"a\"); } catch (e) { e = new Error(\"b\"); }\nreturn 1;",
            &["3:43 only-let-changes"],
        ),
        ("", "n = \"a\";\nreturn n;", &["3:5 type-mismatch"]),
        ("", "n += 0.5;\nreturn n;", &["3:6 no-mixed-numbers"]),
        (
            "declare function later(f: () => i64): void;",
            "later(() => n);\nn += 1;\nreturn n;",
            &["3:13 capture-const"],
        ),
        (
            "function first(xs: (i64 | null)[], i: i64): i64 {
  if (xs[i] === null) return 0;
  i += 1;
  return xs[i] * 2;
}",
            "return first([n, null], 0);",
            &["4:10 index-is-nullable"],
        ),
        (
            "declare function later(f: () => i64): void;
function last(a: () => i64, b: () => i64): void { a = () => 2; later(b); }",
            "let c = 0;\nlast(() => 1, () => c);\nc += 1;\nreturn c;",
            &["5:21 capture-const"],
        ),
    ]);
}

#[test]
fn a_field_takes_the_type_of_its_value() {
    refused(&[
        ("class C { x; }", "return 1;", &["1:11 write-types"]),
        (
            "class C { x = null; }",
            "return 1;",
            &["1:11 null-with-a-type"],
        ),
        (
            "class C { x = []; }",
            "return 1;",
            &["1:15 typed-empty-array"],
        ),
        (
            "class C { x = none; y = 1; }",
            "return new C().x + new C().y;",
            &["1:15 known-name"],
        ),
        (
            "class C { x = 1; }",
            "const c = new C();\nc.x = \"a\";\nreturn c.x;",
            &["4:7 type-mismatch"],
        ),
        (
            "class C { b = this.a; a = 1; }",
            "return new C().b;",
            &["1:15 field-set-before-read"],
        ),
        (
            "class A { x = new B().y; }\nclass B { y = new A().x; }",
            "return 1;",
            &["1:11 write-types"],
        ),
        (
            "class C { a = new C().b; b = 1; }",
            "return 1;",
            &["1:15 write-types"],
        ),
    ]);
    assert_eq!(
        message("class A { x = new B().y; }\nclass B { y = new A().x; }"),
        "the type of `x` depends on itself through its value: write its type"
    );
}

#[test]
fn a_readonly_field_holds_the_literal_it_starts_with() {
    refused(&[
        (
            "class C { readonly x = 0; constructor() { this.x = 5; } }",
            "return new C().x;",
            &["1:52 known-literal"],
        ),
        (
            "class C { readonly kind = \"a\"; }",
            "return new C().kind === \"b\" ? 1 : 2;",
            &["3:8 known-literal"],
        ),
        (
            "class C { readonly kind = \"a\"; }",
            "const k: C[\"kind\"] = \"b\";\nreturn 1;",
            &["3:22 known-literal"],
        ),
        (
            "class C { readonly step = 2; }",
            "let left = new C().step;\nleft -= 1;\nconst k: 2 = new C().step;\nreturn left + k;",
            &[],
        ),
        (
            "interface Named { readonly name: string; }
class C implements Named { readonly name = \"c\"; }
function length(x: Named): i64 { return x.name.length; }",
            "return length(new C());",
            &[],
        ),
    ]);
}

#[test]
fn a_class_made_from_an_error_keeps_the_types_of_its_fields() {
    let base = "class A extends Error { code = 1; readonly part = \"a\"; }\n";
    let with = |class: &str| in_run(&format!("{base}{class}"), "return new B(\"x\").code;");
    assert_eq!(errors(&with("class B extends A { code = 2; }")), [""; 0]);
    assert_eq!(
        errors(&with("class B extends A { code = \"b\"; }")),
        ["2:28 type-mismatch"]
    );
    assert_eq!(
        errors(&with("class B extends A { code: i64 = 2; }")),
        ["2:21 write-types"]
    );
    assert_eq!(
        errors(&with("class B extends A { readonly part = \"b\"; }")),
        ["2:21 write-types"]
    );
}

#[test]
fn a_parameter_of_a_constructor_makes_a_field() {
    refused(&[
        (
            "class C { constructor(protected x: i64) {} }",
            "return 1;",
            &["1:23 plain-parameters"],
        ),
        (
            "class C { constructor(readonly x: i64) {} }",
            "const c = new C(n);\nc.x = 2;\nreturn c.x;",
            &["4:1 readonly-set-once"],
        ),
        (
            "class C { constructor(private x: i64) {} }",
            "return new C(n).x;",
            &["3:8 private-stays-inside"],
        ),
        (
            "class C { y = this.x; constructor(readonly x: i64) {} }",
            "return new C(n).y;",
            &["1:15 field-set-before-read"],
        ),
        (
            "class C { x = 1; constructor(readonly x: i64) {} }",
            "return 1;",
            &["1:39 one-definition"],
        ),
        (
            "class C extends Error { constructor(public x: i64) { this.x += 1; super(\"a\"); } }",
            "return 1;",
            &["1:54 super-once"],
        ),
    ]);
    assert_eq!(
        errors("export function run(private n: i64): i64 { return n; }"),
        ["1:21 valid-syntax"]
    );
}

#[test]
fn a_function_in_code_that_never_runs_reads_what_was_set() {
    let set = "let v: boolean;\nif (n > 3) v = false; else v = n > 2;";
    let read = "[1].every((x) => v)";
    let within = "[1].every((x) => { if (true) return v; return [2].every((y) => v); })";
    refused(&[
        ("", &format!("{set}\nreturn 1;\nassert({read});"), &[]),
        ("", &format!("{set}\nreturn 1;\nassert({within});"), &[]),
        (
            "",
            &format!("{set}\nassert(false);\nassert({read});\nreturn 1;"),
            &[],
        ),
        (
            "",
            &format!("{set}\nconst f = true || {read};\nreturn f ? 1 : 0;"),
            &[],
        ),
        (
            "",
            &format!("let v: boolean;\nreturn 1;\nassert({read});"),
            &["5:25 set-before-read"],
        ),
    ]);
}
