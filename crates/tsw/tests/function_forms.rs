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

#[test]
fn a_local_name_is_not_used_above_its_line() {
    let src = "function f(): i64 {
  return 1;
}

export function run(n: i64): i64 {
  const x = f();
  const f = (): i64 => 2;
  return x + n + f();
}
";
    assert_eq!(errors(src), ["6:13 known-name"]);
    assert_eq!(
        message(src),
        "`f` is declared below this line: move its declaration up"
    );
}

#[test]
fn a_nested_function_is_called_once_what_it_uses_is_declared() {
    let src = "export function run(n: i64): i64 {
  const a = early(n);
  const k = 3;
  function early(x: i64): i64 {
    return x + k;
  }
  return a + early(n);
}
";
    assert_eq!(errors(src), ["2:13 known-name"]);
    let fixed = src.replace(
        "  const a = early(n);\n  const k = 3;\n",
        "  const k = 3;\n  const a = early(n);\n",
    );
    assert_eq!(errors(&fixed), Vec::<String>::new());
}

#[test]
fn a_function_that_calls_itself_writes_its_result() {
    let src = "function down(n: i64) {
  return n <= 0 ? 0 : down(n - 1);
}

export function run(n: i64): i64 {
  const go = (k: i64) => (k <= 0 ? 0 : go(k - 1));
  return go(n) + down(n);
}
";
    assert_eq!(errors(src), ["1:10 write-types", "6:9 write-types"]);
}

#[test]
fn a_pattern_is_checked_part_by_part() {
    let src = "type P = { x: i64; y: i64 };

export function run(p: P, q: P | null, s: string): i64 {
  const { z } = p;
  const { x: a } = q;
  const [b] = p;
  const [c, d] = [1];
  const { x: e = 3 } = p;
  return a + z;
}
";
    assert_eq!(
        errors(src),
        [
            "4:11 known-field",
            "5:20 index-is-nullable",
            "6:9 destructure-names",
            "7:9 destructure-names",
            "8:18 destructure-names",
        ]
    );
}

#[test]
fn a_pattern_in_an_assignment_changes_only_variables() {
    let src = "export function run(n: i64): i64 {
  let a = n;
  const b = 2;
  [a, b] = [b, a];
  return a;
}
";
    assert_eq!(errors(src), ["4:7 only-let-changes"]);
}

#[test]
fn a_switch_on_values_checks_every_case() {
    let src = "export function run(n: i64, s: string | null): i64 {
  switch (n) {
    case \"x\":
      return 1;
    case 1.5:
      return 2;
    case null:
      return 3;
  }
  switch (s) {
    case null:
      return 4;
    case 5:
      return s.length;
  }
  return 0;
}
";
    assert_eq!(
        errors(src),
        [
            "3:10 comparable-values",
            "7:10 never-null",
            "13:10 comparable-values",
        ]
    );
}

#[test]
fn a_case_of_switch_true_is_a_boolean_that_can_be_true() {
    let src = "export function run(n: i64, s: string | null): i64 {
  switch (true) {
    case s:
      return 1;
    case s && n > 3:
      return 2;
    case false:
      return 3;
  }
  return 0;
}
";
    assert_eq!(
        errors(src),
        [
            "3:10 comparable-values",
            "5:10 zero-is-not-missing",
            "7:10 known-literal",
        ]
    );
}

#[test]
fn a_case_is_compared_with_the_type_at_the_start_of_the_switch() {
    let src = "export function run(b: boolean): i64 {
  if (b) {
    switch (b) {
      case true:
        return 1;
      case false:
        return 2;
    }
  }
  return 0;
}
";
    assert_eq!(errors(src), ["6:12 known-literal"]);
}

#[test]
fn a_result_of_a_union_and_text_is_text() {
    let src = "type Size = \"s\" | \"m\";

function either(b: boolean, s: string, z: Size) {
  if (b) {
    return z;
  }
  return s;
}

export function run(b: boolean, s: string): i64 {
  const z: Size = either(b, s, \"m\");
  return z.length;
}
";
    assert_eq!(errors(src), ["11:19 known-literal"]);
}

#[test]
fn a_switch_on_every_boolean_ends_the_function() {
    let src = "export function run(b: boolean): i64 {
  switch (b) {
    case true:
      return 1;
    case false:
      return 2;
  }
}
";
    assert_eq!(errors(src), Vec::<String>::new());
    let missing = src.replace("    case false:\n      return 2;\n", "");
    assert_eq!(errors(&missing), ["1:8 every-path-returns"]);
}

#[test]
fn a_rest_parameter_takes_what_fits_its_list() {
    let sum = "function sum(first: i64, ...more: i64[]): i64 {
  return first + more.length;
}
";
    for (call, want) in [
        ("sum()", "argument-count"),
        ("sum(...[1])", "rest-parameters"),
        ("sum(1, \"a\")", "type-mismatch"),
        ("sum(1, ...[\"a\"])", "type-mismatch"),
        ("sum(1, ...5)", "object-spread"),
        ("Math.max(...[\"a\"])", "type-mismatch"),
    ] {
        let src = format!("{sum}export function run(): i64 {{\n  return {call};\n}}\n");
        let got = errors(&src);
        assert!(got[0].ends_with(want), "{call}: {got:?}");
    }
    let src = format!("{sum}export function run(): i64 {{\n  return sum();\n}}\n");
    assert_eq!(message(&src), "`sum` takes at least 1 argument(s)");
}

#[test]
fn a_function_with_a_rest_parameter_is_not_a_value() {
    for src in [
        "function f(...xs: i64[]): i64 {\n  return xs.length;\n}\nexport function run(): i64 {\n  return [1].map(f).length;\n}\n",
        "function f(...xs: i64[]): i64 {\n  return xs.length;\n}\nexport function run(): i64 {\n  const g: (x: i64) => i64 = f;\n  return g(1);\n}\n",
        "export function run(): i64 {\n  const f = (...xs: i64[]): i64 => xs.length;\n  return [1].map(f).length;\n}\n",
        "export function run(): i64 {\n  const f = (...xs: i64[]): i64 => xs.length;\n  const g = f;\n  return g(1);\n}\n",
        "export function run(): i64 {\n  const f: (x: i64) => i64 = (...xs) => 1;\n  return f(1);\n}\n",
        "export function run(): i64 {\n  const f = (...xs: i64[]): i64 => xs.length;\n  const g = (k: i64): i64 => (k <= 0 ? [1].map(f).length : g(k - 1));\n  return g(1);\n}\n",
    ] {
        let got = errors(src);
        assert!(got[0].ends_with("rest-parameters"), "{src}: {got:?}");
    }
}

#[test]
fn a_rest_parameter_is_written_as_a_list() {
    for (params, want) in [("...xs: i64", "rest-parameters"), ("...xs", "write-types")] {
        let src = format!("function f({params}): i64 {{\n  return 1;\n}}\n");
        let got = errors(&src);
        assert!(got[0].ends_with(want), "{params}: {got:?}");
    }
    let export = "export function f(...xs: i64[]): i64 {\n  return 1;\n}\n";
    assert_eq!(errors(export), ["1:19 plain-parameters"]);
}

#[test]
fn a_function_below_may_be_called_twice_before_its_result_is_known() {
    let src = "export function f(i: i64): i64 {
  let n = 0;
  n = Math.max(3, g()) % 100;
  n += g();
  return i + n + g();
}
function g() {
  return 4;
}
";
    assert!(tsw::compile(src).is_ok());
}

#[test]
fn functions_below_may_wait_for_each_other_in_any_order() {
    let src = "export function f(i: i64): i64 {
  const a = i + g();
  const b = i + h();
  return a + b;
}
function g() {
  return 4;
}
function h() {
  return g() + 1;
}
";
    assert!(tsw::compile(src).is_ok());
}

fn repaired(body: &str) -> Result<String, String> {
    let before = "class Seen { n: i64 = 0; }
class Add { constructor(s: Seen) { s.n += 1; } }
function f(n: i64, s: Seen): void { ";
    let src = format!("{before}{body} }}\n");
    let e = tsw::compile(&src).err().ok_or("it compiles")?;
    assert_eq!(e.rule, Some("statement-does-something"), "{body}: {e}");
    let new = e.fix.ok_or(e.msg)?.apply(&src).expect("the fix applies");
    if let Err(e) = tsw::compile(&new) {
        panic!("{new}: {e}");
    }
    let new = new.strip_prefix(before).expect("the start stays");
    Ok(new.trim_end_matches(" }\n").to_owned())
}

#[test]
fn a_choice_as_a_statement_becomes_an_if() {
    let cases = [
        ("n > 1 && (s.n = 2);", "if (n > 1) s.n = 2;"),
        (
            "(n > 1 || n < 0) && f(1, s);",
            "if (n > 1 || n < 0) f(1, s);",
        ),
        ("n > 1 || f(1, s)", "if (!(n > 1)) f(1, s);"),
        (
            "n > 1 ? f(1, s) : (s.n = 3);",
            "if (n > 1) f(1, s); else s.n = 3;",
        ),
        ("new RangeError(\"n\");", "throw new RangeError(\"n\");"),
    ];
    for (body, want) in cases {
        assert_eq!(repaired(body).as_deref(), Ok(want));
    }
    let inner = repaired("if (n > 0) n > 1 && f(1, s); else f(2, s);");
    let says = inner.expect_err("an `else` would go to the new `if`");
    assert!(says.contains("write `if (n > 1) f(1, s);`"), "{says}");
    assert!(
        repaired("new Map<string, i64>();").is_err(),
        "nothing uses it"
    );
    assert_eq!(repaired("new Add(s);"), Err("it compiles".to_owned()));
}
