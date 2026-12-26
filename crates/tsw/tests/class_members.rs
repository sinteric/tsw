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

fn in_run(class: &str, body: &str) -> String {
    format!("{class}\nexport function run(n: i64): i64 {{\n{body}\n}}\n")
}

#[test]
fn a_private_name_stays_in_its_class() {
    let class = "class A { #n: i64 = 1; same(b: B): boolean { return b.#n === this.#n; } }
class B { #n: i64 = 3; }";
    assert_eq!(
        errors(&in_run(class, "return 1;")),
        ["1:53 private-stays-inside"]
    );
    let outside = in_run("class A { #n: i64 = 1; }", "return new A().#n;");
    assert_eq!(errors(&outside), ["3:16 valid-syntax"]);
    let unknown = in_run(
        "class A { get(): i64 { return this.#n; } }",
        "return new A().get();",
    );
    assert_eq!(errors(&unknown), ["1:36 valid-syntax"]);
}

#[test]
fn a_private_name_is_not_asked_for() {
    let cut = in_run(
        "class A { #n: i64 = 1; of(a: A | null): i64 { return a?.#n ?? 0; } }",
        "return new A().of(null);",
    );
    assert_eq!(
        message(&cut),
        "`?.` does not reach a private name: test the value with `!== null` first"
    );
    let asked = in_run(
        "class A { #n: i64 = 1; has(a: A): boolean { return #n in a; } }",
        "return 1;",
    );
    assert_eq!(errors(&asked), ["1:52 known-operator"]);
}

#[test]
fn a_getter_reads_and_a_setter_sets() {
    let class = "class A {
  n: i64 = 1;
  get up(): i64 { return this.n + 1; }
  set down(to: i64) { this.n = to; }
}";
    let body = "  const a = new A();
  a.up = 3;
  a.down += 1;
  return a.down;";
    assert_eq!(
        errors(&in_run(class, body)),
        [
            "8:3 getters-and-setters",
            "9:3 getters-and-setters",
            "10:10 getters-and-setters",
        ]
    );
}

#[test]
fn a_getter_is_read_again_after_a_test() {
    let class = "class A {
  get last(): { at: i64 } | null { return null; }
}";
    let body = "  const a = new A();
  if (a.last !== null) {
    return a.last.at;
  }
  return 1;";
    assert_eq!(
        message(&in_run(class, body)),
        "{ at: i64 } | null may be null: `a.last` is a getter, which may give another value at each read, so keep it, `const value = a.last;`, and check `value`"
    );
}

#[test]
fn an_accessor_waits_for_the_fields_and_has_one_name() {
    let early = "class A { n: i64; constructor() { const x = this.up; this.n = x; } get up(): i64 { return this.n; } }";
    assert_eq!(
        errors(&in_run(early, "return 1;")),
        ["1:45 field-set-before-read"]
    );
    let set = "class A { n: i64; constructor() { this.up = 1; this.n = 2; } set up(to: i64) { this.n = to; } }";
    assert_eq!(
        errors(&in_run(set, "return 1;")),
        ["1:35 field-set-before-read"]
    );
    let late = "class A { get up(): Promise<i64> { return 1; } }";
    assert_eq!(
        errors(&in_run(late, "return 1;")),
        ["1:19 getters-and-setters"]
    );
    let untyped = "class A { set up(to) { } }";
    assert_eq!(errors(&in_run(untyped, "return 1;")), ["1:18 write-types"]);
    let again = "class A extends Error { get code(): i64 { return 1; } }
class B extends A { code: i64 = 2; }";
    assert_eq!(errors(&in_run(again, "return 1;")), ["2:21 no-extends"]);
}

#[test]
fn a_static_member_is_a_method_or_a_constant() {
    for member in [
        "static n: i64 = 0;",
        "static readonly n: i64;",
        "static get n(): i64 { return 1; }",
        "static { const x = 1; }",
        "static accessor n: i64 = 1;",
    ] {
        let src = in_run(&format!("class A {{ {member} }}"), "return 1;");
        assert_eq!(errors(&src), ["1:11 static-members"], "{member}");
    }
    let plain = in_run("class A { static n: i64 = 4; }", "return A.n;");
    let e = tsw::compile(&plain).err().expect("the field may change");
    let fixed = e.fix.expect("it has a fix").apply(&plain);
    let fixed = fixed.expect("the fix is inside the text");
    assert!(fixed.contains("static readonly n: i64 = 4;"));
    assert_eq!(errors(&fixed), [""; 0]);
}

#[test]
fn a_static_member_is_read_from_its_class() {
    let class = "class A {
  static readonly top: i64 = 4;
  static readonly #deep: i64 = 5;
  private static make(): i64 { return A.#deep; }
  own(): i64 { return this.top; }
}";
    assert_eq!(
        message(&in_run(class, "return 1;")),
        "A has no field `top`: it is static, so it is read from the class, `A.top`"
    );
    let class = class.replace("this.top", "A.make()");
    assert_eq!(errors(&in_run(&class, "return new A().own();")), [""; 0]);
    assert_eq!(
        errors(&in_run(&class, "return A.make();")),
        ["8:8 private-stays-inside"]
    );
    assert_eq!(
        errors(&in_run(&class, "return A.bottom;")),
        ["8:8 known-field"]
    );
    assert_eq!(
        errors(&in_run(&class, "A.top = 3;\nreturn 1;")),
        ["8:1 only-let-changes"]
    );
}

#[test]
fn a_private_constructor_is_called_in_the_class() {
    let class = "class A { private constructor() {} static make(): A { return new A(); } }";
    assert_eq!(errors(&in_run(class, "A.make();\nreturn 1;")), [""; 0]);
    assert_eq!(
        errors(&in_run(class, "const a = new A();\nreturn 1;")),
        ["3:11 private-stays-inside"]
    );
    let extended = "class A extends Error { private constructor() { super(\"a\"); } }
class B extends A {}";
    assert_eq!(errors(&in_run(extended, "return 1;")), ["2:17 no-extends"]);
}

#[test]
fn a_static_member_makes_objects_by_the_name_of_its_class() {
    let class = "class A { static make(): A { return new this(); } }";
    let src = in_run(class, "const a = A.make();\nreturn 1;");
    let e = tsw::compile(&src).err().expect("the class is not named");
    assert_eq!(e.msg, "write the class that is made: `new A(...)`");
    let fixed = e.fix.and_then(|f| f.apply(&src)).expect("it has a fix");
    assert_eq!(errors(&fixed), [""; 0]);
}

#[test]
fn a_static_name_is_used_once_along_the_errors_of_a_class() {
    let class = "class A extends Error { static readonly code: i64 = 1; }
class B extends A { static readonly code: i64 = 2; }";
    assert_eq!(
        errors(&in_run(class, "return B.code;")),
        ["2:21 static-members"]
    );
    let hidden = class.replace("code", "#code");
    assert_eq!(errors(&in_run(&hidden, "return 1;")), [""; 0]);
}
