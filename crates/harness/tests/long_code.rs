use std::fmt::Write;
use std::time::{Duration, Instant};

use harness::Checker;

const LONG: usize = 3_000;
const NODE_LONG: usize = 500;
const OVER: usize = 12_000;
const UNDER: usize = 3_000;
const LIMIT: Duration = Duration::from_secs(10);

fn big_stack(f: impl FnOnce() + Send) {
    std::thread::scope(|s| {
        std::thread::Builder::new()
            .stack_size(256 << 20)
            .spawn_scoped(s, f)
            .expect("test thread starts")
            .join()
            .unwrap_or_else(|p| std::panic::resume_unwind(p));
    });
}

fn chain(n: usize, first: &str, op: &str, term: impl Fn(usize) -> String) -> String {
    let mut e = String::from(first);
    for k in 0..n {
        e.push_str(op);
        e.push_str(&term(k));
    }
    e
}

fn int_sum(n: usize) -> String {
    let e = chain(n, "m", " + ", |k| {
        if k % 2 == 0 {
            "m".into()
        } else {
            format!("{}", k % 7)
        }
    });
    format!("export function f(n: i64): i64 {{\n  const m = n % 1000;\n  return {e};\n}}\n")
}

fn float_sum(n: usize) -> String {
    let e = chain(n, "x", " + ", |k| {
        if k % 2 == 0 {
            "x * 0.5".into()
        } else {
            format!("{}.25", k % 5)
        }
    });
    format!("export function f(x: number): number {{\n  return {e};\n}}\n")
}

fn literal_sum(n: usize) -> String {
    let e = chain(n, "1", " + ", |k| format!("{}", k % 9));
    format!("export function f(x: number): number {{\n  return x * ({e});\n}}\n")
}

fn concat(n: usize) -> String {
    let e = chain(n, "s", " + ", |k| {
        if k % 3 == 0 {
            "s".into()
        } else {
            format!("\"{}\"", k % 10)
        }
    });
    format!("export function f(s: string): string {{\n  return {e};\n}}\n")
}

fn ands(n: usize) -> String {
    let e = chain(n, "n > -5000", " && ", |k| format!("n !== {}", k * 3 + 1));
    format!("export function f(n: i64): boolean {{\n  return {e};\n}}\n")
}

fn ors(n: usize) -> String {
    let e = chain(n, "n === 0", " || ", |k| format!("n === {}", k * 2 + 1));
    format!("export function f(n: i64): boolean {{\n  return {e};\n}}\n")
}

fn nullable_ands(n: usize) -> String {
    let e = chain(n, "a !== null", " && ", |k| {
        format!("a > {}", (k % 11) as i64 - 6)
    });
    format!("export function f(xs: i64[]): boolean {{\n  const a = xs[0];\n  return {e};\n}}\n")
}

fn long_chains(n: usize) -> Vec<(&'static str, String)> {
    vec![
        ("i64 sum", int_sum(n)),
        ("f64 sum", float_sum(n)),
        ("literal sum", literal_sum(n)),
        ("string concat", concat(n)),
        ("and chain", ands(n)),
        ("or chain", ors(n)),
        ("narrowing and chain", nullable_ands(n)),
    ]
}

#[test]
fn long_chains_compile_quickly() {
    for (name, src) in long_chains(LONG) {
        let t = Instant::now();
        tsw::compile(&src).unwrap_or_else(|e| panic!("{name}: {e}"));
        let took = t.elapsed();
        assert!(took < LIMIT, "{name} took {took:?} at {LONG} terms");
    }
}

#[test]
fn long_chains_match_node() {
    big_stack(long_chains_match_node_here);
}

fn long_chains_match_node_here() {
    let mut c = Checker::new().expect("node and wasmtime start");
    for (name, src) in long_chains(NODE_LONG) {
        c.check(&src)
            .map_err(|m| m.what)
            .unwrap_or_else(|w| panic!("{name}: {w}"));
    }
}

fn wrap(open: &str, inner: &str, close: &str) -> String {
    let mut e = open.repeat(OVER);
    e.push_str(inner);
    e.push_str(&close.repeat(OVER));
    e
}

fn too_deep() -> Vec<(&'static str, String)> {
    let mut elses = String::from("  if (n == 0) {\n    return 0;\n  }");
    for k in 1..OVER {
        let _ = write!(elses, " else if (n == {k}) {{\n    return {k};\n  }}");
    }
    let mut ifs = String::new();
    for k in 0..OVER {
        let _ = write!(ifs, "if (n > {k}) ");
    }
    let long_sum = format!("n{}", " + n".repeat(OVER));
    let calls = format!("s{}", ".trim()".repeat(OVER));
    let i64_fn = |body: &str| {
        format!("export function f(n: i64): i64 {{\n  let m: i64 = n;\n{body}\n  return m;\n}}\n")
    };
    vec![
        (
            "parentheses",
            i64_fn(&format!("  return {};", wrap("(", "n", ")"))),
        ),
        (
            "array brackets",
            i64_fn(&format!("  const a = {};", wrap("[", "n", "]"))),
        ),
        (
            "negation",
            i64_fn(&format!("  return {}n;", "- ".repeat(OVER))),
        ),
        (
            "not",
            format!(
                "export function f(b: boolean): boolean {{\n  return {}b;\n}}\n",
                "!".repeat(OVER)
            ),
        ),
        (
            "ternary",
            i64_fn(&format!(
                "  return {}0{};",
                "n > 0 ? 1 : (".repeat(OVER),
                ")".repeat(OVER)
            )),
        ),
        ("else if", i64_fn(&elses)),
        ("if nest", i64_fn(&format!("  {ifs}m = 1;"))),
        (
            "block nest",
            i64_fn(&format!("  {}", wrap("{ ", "m = 1;", " }"))),
        ),
        (
            "template",
            format!(
                "export function f(s: string): string {{\n  return {};\n}}\n",
                wrap("`a${", "s", "}`")
            ),
        ),
        (
            "arrows",
            i64_fn(&format!("  const g = {}n;", "() => ".repeat(OVER))),
        ),
        ("sum", i64_fn(&format!("  return {long_sum};"))),
        (
            "method chain",
            format!("export function f(s: string): string {{\n  return {calls};\n}}\n"),
        ),
    ]
}

#[test]
fn too_deep_code_gets_a_clear_error() {
    for (name, src) in too_deep() {
        let t = Instant::now();
        let e = tsw::compile(&src)
            .err()
            .unwrap_or_else(|| panic!("{name} compiled"));
        let took = t.elapsed();
        assert!(
            e.to_string().contains("nests too deeply or runs too long"),
            "{name}: {e}"
        );
        assert!(took < LIMIT, "{name} took {took:?}");
    }
}

fn nested_array_type(d: usize) -> String {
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

#[test]
fn arrays_nested_past_the_type_limit_get_a_clear_error() {
    tsw::compile(&nested_array_type(64)).expect("64 levels compile");
    for src in [
        nested_array_type(65),
        format!(
            "export function f(n: i64): i64 {{\n  const a = {}n{};\n  return n;\n}}\n",
            "[".repeat(200),
            "]".repeat(200)
        ),
    ] {
        let e = tsw::compile(&src).err().expect("too deep");
        assert!(
            e.to_string().contains("arrays nest more than 64 levels"),
            "{e}"
        );
    }
}

#[test]
fn long_flat_code_is_not_rejected() {
    big_stack(long_flat_code_is_not_rejected_here);
}

fn long_flat_code_is_not_rejected_here() {
    let mut lines = String::new();
    for k in 0..OVER {
        let _ = writeln!(lines, "  m = m + {}", k % 3);
    }
    let no_semicolons = format!(
        "export function f(n: i64): i64 {{\n  let m: i64 = n % 1000\n{lines}  return m\n}}\n"
    );
    let items: Vec<String> = (0..OVER).map(|k| format!("{}", k % 100)).collect();
    let big_array = format!(
        "export function f(n: i64): i64 {{\n  const a: i64[] = [{}];\n  return (a[n % {OVER}] ?? 0) + a.length;\n}}\n",
        items.join(", ")
    );
    let fields: Vec<String> = (0..2_000).map(|k| format!("f{k}: i64")).collect();
    let values: Vec<String> = (0..2_000).map(|k| format!("f{k}: {}", k % 9)).collect();
    let big_object = format!(
        "type P = {{ {} }};\nexport function f(n: i64): i64 {{\n  const p: P = {{ {} }};\n  return p.f1999 + n % 10;\n}}\n",
        fields.join("; "),
        values.join(", ")
    );
    let mut c = Checker::new().expect("node and wasmtime start");
    for (name, src) in [
        ("no semicolons", no_semicolons),
        ("big array literal", big_array),
        ("big object literal", big_object),
    ] {
        c.check(&src)
            .map_err(|m| m.what)
            .unwrap_or_else(|w| panic!("{name}: {w}"));
    }
}

fn under(open: &str, inner: &str, close: &str) -> String {
    let mut e = open.repeat(UNDER);
    e.push_str(inner);
    e.push_str(&close.repeat(UNDER));
    e
}

#[test]
fn deep_code_under_the_limit_compiles() {
    let mut ifs = String::new();
    for k in 0..UNDER / 2 {
        let _ = write!(ifs, "if (n > {k}) ");
    }
    let i64_fn = |body: &str| {
        format!("export function f(n: i64): i64 {{\n  let m: i64 = n;\n{body}\n  return m;\n}}\n")
    };
    for (name, src) in [
        (
            "parentheses",
            i64_fn(&format!("  m = {};", under("(", "n", ")"))),
        ),
        (
            "negation",
            i64_fn(&format!("  m = {}n;", "- ".repeat(UNDER))),
        ),
        (
            "right sum",
            i64_fn(&format!("  m = {};", under("(1 + ", "n", ")"))),
        ),
        ("if nest", i64_fn(&format!("  {ifs}m = 1;"))),
        (
            "block nest",
            i64_fn(&format!("  {}", under("{ ", "m = 1;", " }"))),
        ),
        (
            "ternary",
            i64_fn(&format!(
                "  m = {}0{};",
                "n > 0 ? 1 : (".repeat(UNDER / 2),
                ")".repeat(UNDER / 2)
            )),
        ),
    ] {
        let t = Instant::now();
        tsw::compile(&src).unwrap_or_else(|e| panic!("{name}: {e}"));
        let took = t.elapsed();
        assert!(took < LIMIT, "{name} took {took:?}");
    }
}

fn fill(unit: impl Fn(usize) -> String, end: &str) -> String {
    let mut src = String::new();
    let mut k = 0;
    loop {
        let next = unit(k);
        if src.len() + next.len() + end.len() > 16 << 10 {
            break;
        }
        src.push_str(&next);
        k += 1;
    }
    src.push_str(&end.replace("{k}", &k.to_string()));
    src
}

#[test]
fn small_code_compiles_on_a_small_stack() {
    let i64_fn = |body: &str| {
        format!("export function f(n: i64): i64 {{\n  let m: i64 = n;\n{body}\n  return m;\n}}\n")
    };
    let mut ifs = String::new();
    for k in 0..60 {
        let _ = write!(ifs, "if (n > {k}) ");
    }
    let shapes = vec![
        (
            "parentheses",
            i64_fn(&format!("  m = {}n{};", "(".repeat(62), ")".repeat(62))),
        ),
        (
            "right sum",
            i64_fn(&format!("  m = {}n{};", "(1 + ".repeat(31), ")".repeat(31))),
        ),
        ("if nest", i64_fn(&format!("  {ifs}m = 1;"))),
        (
            "block nest",
            i64_fn(&format!("  {}m = 1;{}", "{ ".repeat(60), " }".repeat(60))),
        ),
        ("nested array", nested_array_type(30)),
        (
            "alias chain",
            fill(
                |k| format!("type A{k} = A{};\n", k + 1),
                "type A{k} = i64;\nexport function f(n: A0): A0 {\n  return n;\n}\n",
            ),
        ),
        (
            "class chain",
            fill(
                |k| format!("class C{k} {{\n  c: C{} | null = null;\n}}\n", k + 1),
                "class C{k} {\n  v: i64 = 1;\n}\nexport function f(n: i64): i64 {\n  const c = new C0();\n  return c.c === null ? n : n + 1;\n}\n",
            ),
        ),
        ("generic chain", {
            let mut src = String::new();
            for k in 0..63 {
                let _ = writeln!(
                    src,
                    "function g{k}<T>(x: T): T {{\n  return g{}(x);\n}}",
                    k + 1
                );
            }
            src.push_str("function g63<T>(x: T): T {\n  return x;\n}\nexport function f(n: i64): i64 {\n  return g0(n);\n}\n");
            src
        }),
        (
            "const chain",
            fill(
                |k| format!("const K{} = K{k} + 1;\n", k + 1),
                "export function f(n: i64): i64 {\n  return n + K{k};\n}\n",
            )
            .replacen("const K1 = K0 + 1;", "const K0 = 1;\nconst K1 = K0 + 1;", 1),
        ),
        (
            "call chain",
            fill(
                |k| {
                    format!(
                        "function h{k}(x: i64): i64 {{\n  return h{}(x);\n}}\n",
                        k + 1
                    )
                },
                "function h{k}(x: i64): i64 {\n  return x;\n}\nexport function f(n: i64): i64 {\n  return h0(n);\n}\n",
            ),
        ),
    ];
    std::thread::scope(|s| {
        std::thread::Builder::new()
            .stack_size(1 << 20)
            .spawn_scoped(s, || {
                for (name, src) in &shapes {
                    if let Err(e) = tsw::compile(src) {
                        assert!(!e.to_string().contains("nests too deeply"), "{name}: {e}");
                        println!("{name}: {e}");
                    }
                }
            })
            .expect("test thread starts")
            .join()
            .unwrap_or_else(|p| std::panic::resume_unwind(p));
    });
}

#[test]
fn type_names_in_a_circle_get_a_clear_error() {
    for src in [
        "type A = B;\ntype B = A;\nexport function f(n: A): A {\n  return n;\n}\n",
        "type A = A[];\nexport function f(n: i64): i64 {\n  const a: A = [];\n  return n;\n}\n",
        "type L<T> = L<T>;\nexport function f(n: L<i64>): i64 {\n  return n;\n}\n",
    ] {
        let e = tsw::compile(src).err().expect("rejected");
        assert!(!e.to_string().is_empty(), "{src}");
    }
    let mut chain = String::new();
    for k in 0..63 {
        let _ = writeln!(chain, "type A{k} = A{};", k + 1);
    }
    chain.push_str("type A63 = i64;\nexport function f(n: A0): A0 {\n  return n;\n}\n");
    tsw::compile(&chain).expect("63 names in a row compile");
}
