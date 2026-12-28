use std::fmt::Write as _;
use std::time::{Duration, Instant};

fn told(body: &str) -> Vec<String> {
    let src = format!("export function run(n: i64): i64 {{\n{body}\n}}");
    let Err(e) = tsw::compile(&src) else {
        return vec![];
    };
    e.all()
        .map(|e| {
            format!(
                "{}:{} {} [{}]",
                e.line - 1,
                e.col,
                e.msg,
                e.rule.unwrap_or("-")
            )
        })
        .collect()
}

#[test]
fn local_functions_use_what_is_declared_below_them() {
    for body in [
        "const f = () => g() + 1; const g = () => n; return f();",
        "const f = () => c + d; let c = n; const d = 2; c += 1; return f();",
        "const f = () => g(), g = () => n; return f();",
        "const f = () => h(); const c = n; function h() { return c; } return f();",
        "const f = <T,>(x: T): T => g() > 0 ? x : x; const g = () => n; return f(1);",
        "const f = (k: i64): i64 => k <= 0 ? 0 : g(k); const g = (k: i64): i64 => f(k - 1); return f(n);",
        "function f(k: i64): i64 { return k <= 0 ? c : g(k); } const c = n; const g = (k: i64): i64 => f(k - 1); return f(n);",
        "const f = (k: i64) => { if (k > 0) g(k); }; const g = (k: i64) => { f(k - 1); }; f(n); return n;",
        "switch (n) { case 1: const f = (k: i64): i64 => k <= 0 ? 0 : g(k); const g = (k: i64): i64 => f(k - 1); return f(n); default: return 0; }",
    ] {
        assert_eq!(told(body), Vec::<String>::new(), "{body}");
    }
}

#[test]
fn one_that_runs_too_early_is_refused() {
    let early = "values that are declared below this line: call it after them [known-name]";
    for (body, at) in [
        (
            "const f = () => g();\nconst x = f();\nconst g = () => n;\nreturn x;",
            "2:11 `f`",
        ),
        (
            "const f = () => c;\nconst all = [f];\nconst c = n;\nreturn all.length;",
            "2:14 `f`",
        ),
        (
            "const f = (k: i64): i64 => k <= 0 ? 0 : g(k);\nf(n);\nconst g = (k: i64): i64 => f(k - 1);\nreturn n;",
            "2:1 `f`",
        ),
    ] {
        assert_eq!(told(body), [format!("{at} uses {early}")], "{body}");
    }
}

#[test]
fn those_in_a_circle_write_what_they_return() {
    let got = told(
        "const f = (k: i64) => k <= 0 ? 0 : g(k);\nconst g = (k: i64) => f(k - 1);\nreturn f(n);",
    );
    assert_eq!(got.len(), 2, "{got:?}");
    for (e, name) in got.iter().zip(["f", "g"]) {
        assert!(e.contains(&format!("what `{name}` returns")), "{e}");
        assert!(e.ends_with("[write-types]"), "{e}");
    }
    let own = "const f = async (k: i64) => k <= 0 ? 0 : await f(k - 1);\nreturn n;";
    assert!(told(own)[0].ends_with("[write-types]"), "{:?}", told(own));
}

#[test]
fn a_mistake_in_one_of_them_is_told_once() {
    let got = told(
        "const f = (k: i64): i64 => g(\"x\");\nconst g = (k: i64): i64 => f(k - 1);\nreturn f(n);",
    );
    assert_eq!(got, ["1:30 expected i64, got string [type-mismatch]"]);
}

#[test]
fn many_of_them_compile_in_time() {
    let mut body = String::new();
    for i in 0..1000 {
        let _ = writeln!(
            body,
            "const f{i} = (k: i64): i64 => k <= 0 ? {i} : f{}(k - 1);",
            (i + 1) % 1000
        );
    }
    body.push_str("return f0(n);");
    let from = Instant::now();
    assert_eq!(told(&body), Vec::<String>::new(), "a long circle");
    let chain = body.replace("f0(k - 1)", "k");
    assert_eq!(told(&chain), Vec::<String>::new(), "a long chain");
    assert!(from.elapsed() < Duration::from_secs(20), "too slow");
}
