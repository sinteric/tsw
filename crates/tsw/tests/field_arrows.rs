fn errors(src: &str) -> Vec<String> {
    let Err(e) = tsw::compile(src) else {
        return vec![];
    };
    e.all()
        .map(|e| format!("{}:{} {}", e.line, e.col, e.rule.unwrap_or("-")))
        .collect()
}

fn made(class: &str, use_it: &str) -> String {
    format!("{class}\nexport function f(): void {{ {use_it} }}")
}

#[test]
fn an_arrow_function_in_a_field_uses_the_object() {
    for (class, body) in [
        (
            "class A { n = 0; add = (x: i64) => { this.n += x; return this; }; }",
            "const a: A = new A().add(1).add(2);",
        ),
        (
            "class A { n = 1; twice = () => this.once() * 2; once = () => this.n; }",
            "const a: i64 = new A().twice();",
        ),
        (
            "class A { n = 1; both = () => this.total() + 1; total() { return this.n; } }",
            "const a: i64 = new A().both();",
        ),
        (
            "class A { #n = 1; #up = () => { this.#n += 1; }; run = () => this.#up(); }",
            "const a = new A(); a.run();",
        ),
        (
            "class A<T> { xs: T[] = []; add = (x: T) => { this.xs.push(x); }; }",
            "const a = new A<string>(); a.add(\"x\"); const g: (x: string) => void = a.add;",
        ),
        (
            "class A { n = 1; load = async () => this.n; }",
            "const g: () => Promise<i64> = new A().load;",
        ),
        (
            "class A extends Error { n = 1; show = () => this.message; }
class B extends A { more = () => this.show(); }",
            "const a: string = new B(\"x\").more();",
        ),
        (
            "interface Ups { up: (by: i64) => void; }
class A implements Ups { n = 0; up = (by: i64) => { this.n += by; }; }",
            "const u: Ups = new A(); u.up(1);",
        ),
        (
            "class A { plain = (x: i64) => x + 1; n: i64; constructor() { this.n = this.plain(1); } }",
            "const a = new A();",
        ),
    ] {
        let src = made(class, body);
        assert_eq!(errors(&src), Vec::<String>::new(), "{src}");
    }
}

#[test]
fn such_a_field_is_read_only_once_the_object_is_whole() {
    for (class, at) in [
        (
            "class A { n: i64; add = () => this.n; constructor() { const f = this.add; f(); this.n = 1; } }",
            "1:65",
        ),
        (
            "class A { n: i64; add = () => this.n; constructor() { this.add(); this.n = 1; } }",
            "1:55",
        ),
        (
            "class A { n: i64; add = () => this.n; constructor(on: (f: () => i64) => void) { on(this.add); this.n = 1; } }",
            "1:84",
        ),
        (
            "class A { n = 1; get = () => this.n; first = this.get(); }",
            "1:46",
        ),
        (
            "class A { n: i64; get = () => this.n; copy = this.get; constructor() { this.n = 1; } }",
            "1:46",
        ),
        (
            "class A { first = this.get(); n = 1; get = () => this.n; }",
            "1:19",
        ),
        ("class A { n = 1; all = [() => this.n]; }", "1:31"),
    ] {
        let src = made(class, "");
        assert_eq!(
            errors(&src),
            [format!("{at} field-set-before-read")],
            "{src}"
        );
    }
}

#[test]
fn fields_whose_types_ask_for_each_other_write_one() {
    let circle = "class A { a = (n: i64) => this.b(n); b = (n: i64) => this.a(n); }";
    assert_eq!(errors(&made(circle, "")), ["1:11 write-types"]);
    let itself = "class A { a = () => { return this.a; }; }";
    assert_eq!(errors(&made(itself, "")), ["1:30 write-types"]);
    let written =
        "class A { a = (n: i64): i64 => (n > 0 ? this.b(n - 1) : 0); b = (n: i64) => this.a(n); }";
    let written = made(written, "const n: i64 = new A().b(3);");
    assert_eq!(errors(&written), Vec::<String>::new(), "one type is enough");
}
