fn first(src: &str) -> (String, Option<String>) {
    let Err(e) = tsw::compile(src) else {
        panic!("it compiles: {src}");
    };
    let fixed = e.fix.as_ref().and_then(|f| f.apply(src));
    (format!("{}: {}", e.rule.unwrap_or("-"), e.msg), fixed)
}

fn fixed(src: &str) -> String {
    let mut text = src.to_owned();
    while let Err(e) = tsw::compile(&text) {
        let fix = e.fix.as_ref().unwrap_or_else(|| panic!("{e}\n{text}"));
        text = fix.apply(&text).expect("a fix inside the text");
    }
    text
}

#[test]
fn a_test_of_a_number_read_from_text_becomes_a_test_for_null() {
    for (test, want) in [
        ("Number.isNaN(v)", "v === null"),
        ("!Number.isNaN(v)", "v !== null"),
        ("isNaN(v)", "v === null"),
        ("Number.isNaN(Number(t))", "parseF64(t) === null"),
        ("Number.isInteger(v)", "(v !== null && Number.isInteger(v))"),
        ("!Number.isFinite(v)", "(v === null || !Number.isFinite(v))"),
        (
            "Number.isSafeInteger(Number(t))",
            "Number.isSafeInteger(parseF64(t) ?? NaN)",
        ),
    ] {
        let src = |test: &str, read: &str| {
            format!(
                "export function f(t: string): string {{\n  const v = {read}(t);\n  return {test} ? \"a\" : `${{v ?? \"\"}}`;\n}}"
            )
        };
        assert_eq!(fixed(&src(test, "Number")), src(want, "parseF64"), "{test}");
    }
}

#[test]
fn a_test_of_a_value_that_may_be_missing_keeps_its_answer() {
    let src = |test: &str| {
        format!(
            "export function f(n?: number): boolean {{\n  let v = parseF64(\"1\");\n  if (n != null) v = null;\n  return {test};\n}}"
        )
    };
    for (test, want) in [
        ("Number.isNaN(n)", "(n != null && Number.isNaN(n))"),
        ("!Number.isNaN(n)", "(n == null || !Number.isNaN(n))"),
        ("Number.isNaN(v)", "(v !== null && Number.isNaN(v))"),
    ] {
        assert_eq!(fixed(&src(test)), src(want), "{test}");
    }
    let (says, _) = first(&src("Number.isInteger(n)"));
    assert_eq!(
        says,
        "index-is-nullable: `Number.isInteger` tests a number, and this is f64 | undefined, which may be missing: a missing value is no number, so write `(n != null && Number.isInteger(n))`"
    );
}

#[test]
fn a_condition_on_a_trimmed_text_asks_for_text_that_is_not_empty() {
    let src = |test: &str| {
        format!(
            "export function f(o: {{ t?: string }}, a?: string): boolean {{\n  return {test} ? true : false;\n}}"
        )
    };
    for (test, want) in [
        ("a?.trim()", "(a != null && a.trim() !== \"\")"),
        ("!a?.trim()", "(a == null || a.trim() === \"\")"),
        ("o.t?.trimEnd()", "(o.t != null && o.t.trimEnd() !== \"\")"),
        ("a?.toLowerCase()", "a?.toLowerCase() != null"),
    ] {
        assert_eq!(fixed(&src(test)), src(want), "{test}");
    }
}

#[test]
fn a_method_that_may_be_left_out_becomes_a_field() {
    let src = |merge: &str| {
        format!(
            "interface Step<S> {{\n  run(state: S): S;\n  {merge};\n}}\nexport function f(n: i64): i64 {{\n  const s: Step<i64> = {{ run: (x) => x + 1 }};\n  return s.merge?.(n, s) ?? s.run(n);\n}}"
        )
    };
    let want = src("merge?: (a: S, next: Step<S>) => S | null");
    assert_eq!(fixed(&src("merge?(a: S, next: Step<S>): S | null")), want);
    let (says, fix) = first(&src("merge?<T>(a: T): T"));
    assert_eq!(
        (says.as_str(), fix),
        (
            "plain-fields: a method is always there: for a function that may be left out write a field, `merge?: () => T`",
            None
        )
    );
}

#[test]
fn a_field_named_by_a_type_parameter_takes_only_its_own_type() {
    let head = "interface Doc { title: string; size: number }\n";
    for (line, says) in [
        (
            "function w<K extends keyof Doc>(d: Doc, key: K, v: string): Doc { return { ...d, [key]: v }; }",
            "type-mismatch: expected Doc[K], got string",
        ),
        (
            "function w<T extends object, K extends keyof T>(d: T, key: K, v: string): T { return { ...d, [key]: v }; }",
            "type-mismatch: expected T[K], got string",
        ),
        (
            "function w<K extends keyof Doc>(d: Partial<Doc>, key: K): Doc[K] { return d[key]; }",
            "type-mismatch: expected Doc[K], got { title?: string; size?: f64 }[K]",
        ),
        (
            "function w<K extends string>(): Record<K, i64> { return {}; }",
            "type-mismatch: expected Record<K, i64>, got {}",
        ),
    ] {
        let src = format!("{head}{line}\nexport function f(): i64 {{ return 1; }}");
        assert_eq!(first(&src).0, says, "{line}");
    }
}

#[test]
fn an_empty_record_of_named_keys_is_refused_where_the_keys_are_known() {
    let src = "function start<K extends string>(key: K): Record<K, i64> {
  const all = {} as Record<K, i64>;
  all[key] = 1;
  return all;
}
export function f(k: \"a\" | \"b\", t: string): i64 {
  return Object.keys(start(t)).length + Object.keys(start(k)).length;
}";
    assert_eq!(
        first(src).0,
        "every-field: in `start<\"a\" | \"b\">` called at 7:53: missing field `a`"
    );
}

#[test]
fn calls_inside_each_other_that_do_not_fit_are_refused_quickly() {
    let nested = |inner: &str| {
        (0..40).fold(inner.to_owned(), |e, _| {
            format!("id({{ k: \"x\", to: {e} }})")
        })
    };
    let src = |inner: &str| {
        format!(
            "type R = {{ k: \"x\" | \"y\"; to: R | null }};\nfunction id<T>(x: T): T {{ return x; }}\nexport function f(): string {{ const r: R = {}; return r.k; }}",
            nested(inner)
        )
    };
    assert!(tsw::compile(&src("null")).is_ok(), "a row in each call");
    assert!(
        first(&src("2")).0.starts_with("type-mismatch: "),
        "a number at the end"
    );
}
