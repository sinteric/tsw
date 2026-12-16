use std::fmt::Write;
use std::time::{Duration, Instant};

use harness::Checker;

const DEPTH: usize = 40;
const LIMIT: Duration = Duration::from_secs(2);

fn method_chain(d: usize) -> String {
    let mut e = String::from("s");
    for k in 0..d {
        e.push_str(if k % 2 == 0 {
            ".trim()"
        } else {
            ".toUpperCase()"
        });
    }
    format!("export function f(s: string): string {{\n  return {e};\n}}\n")
}

fn string_ternary(d: usize) -> String {
    let mut e = String::from("\"z\"");
    for k in 0..d {
        e = format!("(n > {k} ? {e} : \"a{k}\")");
    }
    format!("export function f(n: i64): string {{\n  return {e};\n}}\n")
}

fn number_ternary(d: usize) -> String {
    let mut e = String::from("n");
    for k in 0..d {
        e = format!("(n > {k} ? {e} + 1 : {k})");
    }
    format!("export function f(n: i64): i64 {{\n  return {e};\n}}\n")
}

fn nested_array(d: usize) -> String {
    let mut e = String::from("n");
    let mut t = String::from("i64");
    for _ in 0..d {
        e = format!("[{e}]");
        t = format!("{t}[]");
    }
    format!(
        "export function f(n: i64): i64 {{\n  const a: {t} = {e};\n  return a.length + n;\n}}\n"
    )
}

fn generic_calls(d: usize) -> String {
    let mut e = String::from("s");
    for _ in 0..d {
        e = format!("id({e})");
    }
    format!(
        "function id<T>(x: T): T {{\n  return x;\n}}\nexport function f(s: string): string {{\n  return {e};\n}}\n"
    )
}

fn sum_chain(d: usize) -> String {
    let mut src = String::new();
    let _ = writeln!(src, "export function f(xs: i64[]): i64 {{");
    let mut e = String::from("xs");
    for _ in 0..d {
        e.push_str(".map((x: i64) => x + 1)");
    }
    let _ = writeln!(
        src,
        "  return {e}.reduce((a: i64, x: i64) => a + x, 0);\n}}"
    );
    src
}

fn compiles_fast(name: &str, src: &str) {
    let t = Instant::now();
    tsw::compile(src).unwrap_or_else(|e| panic!("{name}: {e}"));
    let took = t.elapsed();
    assert!(took < LIMIT, "{name} took {took:?} at depth {DEPTH}");
}

fn all() -> Vec<(&'static str, String)> {
    vec![
        ("method chain", method_chain(DEPTH)),
        ("string ternary", string_ternary(DEPTH)),
        ("number ternary", number_ternary(DEPTH)),
        ("nested array", nested_array(DEPTH)),
        ("generic calls", generic_calls(DEPTH)),
        ("map chain", sum_chain(DEPTH)),
    ]
}

#[test]
fn deep_nesting_compiles_in_linear_time() {
    for (name, src) in all() {
        compiles_fast(name, &src);
    }
}

#[test]
fn deep_nesting_matches_node() {
    let mut c = Checker::new().expect("node and wasmtime start");
    for (name, src) in all() {
        c.check(&src)
            .map_err(|m| m.what)
            .unwrap_or_else(|w| panic!("{name}: {w}"));
    }
}
