use std::fmt::Write as _;
use std::str::FromStr;

use rust_decimal::{Decimal, RoundingStrategy};

const CHUNK: usize = 100;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn operand(&mut self) -> String {
        let digits = 1 + self.below(12);
        let mut m = String::new();
        for _ in 0..digits {
            let _ = write!(m, "{}", self.below(10));
        }
        let m = m.trim_start_matches('0');
        let m = if m.is_empty() { "0" } else { m };
        let scale = self.below(11) as usize;
        let mut s = if scale == 0 {
            m.to_owned()
        } else {
            let padded = format!("{m:0>width$}", width = scale + 1);
            let (a, b) = padded.split_at(padded.len() - scale);
            format!("{a}.{b}")
        };
        if m != "0" && self.below(3) == 0 {
            s.insert(0, '-');
        }
        s
    }
}

struct Case {
    expr: String,
    want: String,
}

fn d(s: &str) -> Decimal {
    Decimal::from_str(s).expect("rust_decimal reads the operand")
}

fn lit(s: &str) -> String {
    format!("decimal(\"{s}\")")
}

fn read(s: &str) -> String {
    if d(s).is_zero() && s.contains('.') {
        format!("(parseDecimal(\"{s}\") ?? decimal(\"1\"))")
    } else {
        lit(s)
    }
}

fn fixed(x: Decimal, n: u32) -> String {
    let r = x
        .round_dp_with_strategy(n, RoundingStrategy::MidpointNearestEven)
        .to_string();
    let have = r.split_once('.').map_or(0, |(_, f)| f.len());
    let pad = n as usize - have;
    match (have, pad) {
        (_, 0) => r,
        (0, _) => format!("{r}.{}", "0".repeat(pad)),
        _ => format!("{r}{}", "0".repeat(pad)),
    }
}

fn case(rng: &mut Rng) -> Option<Case> {
    let (a, b) = (rng.operand(), rng.operand());
    let (x, y) = (d(&a), d(&b));
    let (la, lb) = (lit(&a), lit(&b));
    let (expr, want) = match rng.below(8) {
        0 => (
            format!("{la}.add({})", read(&b)),
            x.checked_add(y)?.to_string(),
        ),
        1 => (
            format!("{la}.sub({})", read(&b)),
            x.checked_sub(y)?.to_string(),
        ),
        2 => (format!("{la}.mul({lb})"), x.checked_mul(y)?.to_string()),
        3 => (format!("{la}.div({lb})"), x.checked_div(y)?.to_string()),
        4 => {
            let n = rng.below(8);
            let r = x.round_dp_with_strategy(n as u32, RoundingStrategy::MidpointNearestEven);
            (format!("{la}.round({n})"), r.to_string())
        }
        5 => {
            let n = rng.below(29);
            let q = x.checked_div(y)?;
            let r = q.round_dp_with_strategy(n as u32, RoundingStrategy::MidpointNearestEven);
            (format!("{la}.div({lb}).round({n})"), r.to_string())
        }
        6 => {
            let n = rng.below(29) as u32;
            (format!("{la}.toFixed({n})"), fixed(x, n))
        }
        _ => {
            let c = match x.cmp(&y) {
                std::cmp::Ordering::Less => -1,
                std::cmp::Ordering::Equal => 0,
                std::cmp::Ordering::Greater => 1,
            };
            (format!("`${{{la}.cmp({lb})}}`"), c.to_string())
        }
    };
    Some(Case { expr, want })
}

fn edges() -> Vec<Case> {
    let fixed: [(&str, &str); 38] = [
        (
            "decimal(\"1\").div(decimal(\"3\"))",
            "0.3333333333333333333333333333",
        ),
        (
            "decimal(\"2\").div(decimal(\"3\"))",
            "0.6666666666666666666666666667",
        ),
        (
            "decimal(\"1\").div(decimal(\"7\"))",
            "0.1428571428571428571428571429",
        ),
        ("decimal(\"10\").div(decimal(\"4\"))", "2.50"),
        ("decimal(\"1.50\").div(decimal(\"3\"))", "0.50"),
        ("decimal(\"2.5\").round(0)", "2"),
        ("decimal(\"3.5\").round(0)", "4"),
        ("decimal(\"-2.5\").round(0)", "-2"),
        ("decimal(\"-3.5\").round(0)", "-4"),
        ("decimal(\"1.005\").round(2)", "1.00"),
        ("decimal(\"1.0051\").round(2)", "1.01"),
        ("decimal(\"0.1\").add(decimal(\"0.2\"))", "0.3"),
        ("decimal(\"1.10\").add(decimal(\"2.205\"))", "3.305"),
        ("decimal(\"-0.00\").add(decimal(\"0\"))", "0"),
        ("decimal(\"1.5\").sub(decimal(\"1.5\"))", "0.0"),
        (
            "decimal(\"79228162514264337593543950335\").sub(decimal(\"1\"))",
            "79228162514264337593543950334",
        ),
        ("decimal(\"-12.345\").abs()", "12.345"),
        ("decimal(\"12.345\").neg()", "-12.345"),
        ("decimal(\"0\").neg()", "0"),
        (
            "toDecimal(-9223372036854775807 - 1)",
            "-9223372036854775808",
        ),
        ("toDecimal(42)", "42"),
        (
            "decimal(\"0.0000000000000000000000000001\").mul(decimal(\"1\"))",
            "0.0000000000000000000000000001",
        ),
        ("decimal(\"2\").toFixed(2)", "2.00"),
        ("decimal(\"31\").toFixed(2)", "31.00"),
        ("decimal(\"2.005\").toFixed(2)", "2.00"),
        ("decimal(\"2.015\").toFixed(2)", "2.02"),
        ("decimal(\"2.5\").toFixed(0)", "2"),
        ("decimal(\"3.5\").toFixed(0)", "4"),
        ("decimal(\"-0.001\").toFixed(2)", "0.00"),
        ("decimal(\"-1.239\").toFixed(2)", "-1.24"),
        ("decimal(\"0\").toFixed(3)", "0.000"),
        (
            "decimal(\"12.3456\").toFixed(28)",
            "12.3456000000000000000000000000",
        ),
        (
            "decimal(\"79228162514264337593543950335\").toFixed(28)",
            "79228162514264337593543950335.0000000000000000000000000000",
        ),
        ("decimal(\"9.995\").toFixed(2)", "10.00"),
        ("decimal(\"0.125\").toFixed(2)", "0.12"),
        ("decimal(\"1.015\").toFixed(2)", "1.02"),
        (
            "decimal(\"2\").add((parseDecimal(\"0.00\") ?? decimal(\"1\")))",
            "2",
        ),
        ("decimal(\"2\").mul(decimal(\"1.00\"))", "2.00"),
    ];
    fixed
        .iter()
        .map(|(e, w)| Case {
            expr: (*e).to_owned(),
            want: (*w).to_owned(),
        })
        .collect()
}

fn program(cases: &[Case]) -> String {
    let mut src = String::new();
    for (k, chunk) in cases.chunks(CHUNK).enumerate() {
        let _ = writeln!(src, "export function chunk{k}(): i64 {{");
        for (i, c) in chunk.iter().enumerate() {
            let _ = writeln!(
                src,
                "  if (`${{{}}}` !== \"{}\") {{ return {}; }}",
                c.expr,
                c.want,
                i + 1
            );
        }
        src.push_str("  return 0;\n}\n");
    }
    src
}

fn cases() -> Vec<Case> {
    let mut rng = Rng(0x005e_edde_c1a1);
    let mut out = edges();
    while out.len() < 3_000 {
        if let Some(c) = case(&mut rng) {
            out.push(c);
        }
    }
    out
}

fn wasmtime_call(wasm: &[u8], name: &str) -> Result<i64, String> {
    let engine = wasmtime::Engine::default();
    let module = wasmtime::Module::new(&engine, wasm).expect("valid module");
    let mut store = wasmtime::Store::new(&engine, ());
    let inst = wasmtime::Linker::new(&engine)
        .instantiate(&mut store, &module)
        .expect("instantiates");
    let f = inst
        .get_typed_func::<(), i64>(&mut store, name)
        .expect("exports the function");
    f.call(&mut store, ()).map_err(|e| e.to_string())
}

fn wasmi_call(wasm: &[u8], name: &str) -> Result<i64, String> {
    let engine = wasmi::Engine::default();
    let module = wasmi::Module::new(&engine, wasm).expect("valid module");
    let mut store = wasmi::Store::new(&engine, ());
    let inst = wasmi::Linker::new(&engine)
        .instantiate_and_start(&mut store, &module)
        .expect("instantiates");
    let f = inst
        .get_typed_func::<(), i64>(&store, name)
        .expect("exports the function");
    f.call(&mut store, ()).map_err(|e| e.to_string())
}

type Call = fn(&[u8], &str) -> Result<i64, String>;

const ENGINES: [(&str, Call); 2] = [("wasmtime", wasmtime_call), ("wasmi", wasmi_call)];

#[test]
fn decimal_matches_rust_decimal_on_both_engines() {
    let cases = cases();
    let wasm = tsw::compile(&program(&cases)).expect("compiles").wasm;
    for (engine, call) in ENGINES {
        for k in 0..cases.len().div_ceil(CHUNK) {
            let at = call(&wasm, &format!("chunk{k}"));
            let bad = match at {
                Ok(0) => continue,
                Ok(i) => &cases[k * CHUNK + i as usize - 1],
                Err(e) => {
                    let one = cases[k * CHUNK..]
                        .iter()
                        .take(CHUNK)
                        .find(|c| {
                            let w = tsw::compile(&program(std::slice::from_ref(*c)))
                                .expect("compiles")
                                .wasm;
                            call(&w, "chunk0").is_err()
                        })
                        .map_or("?", |c| c.expr.as_str());
                    panic!("{engine}: `{one}` stopped: {e}");
                }
            };
            panic!("{engine}: `{}` is not {}", bad.expr, bad.want);
        }
    }
}

#[test]
fn decimal_stops_where_it_cannot_be_exact() {
    let src = "export function zero(): i64 { return decimal(\"1\").div(decimal(\"0.00\")).cmp(decimal(\"0\")); }
export function big(): i64 { return decimal(\"79228162514264337593543950335\").add(decimal(\"1\")).cmp(decimal(\"0\")); }
export function inexact(): i64 { return decimal(\"0.00000000000001\").mul(decimal(\"0.000000000000001\")).cmp(decimal(\"0\")); }
export function negative(): i64 { return decimal(\"1\").round(-1).cmp(decimal(\"0\")); }
export function fine(): i64 { return decimal(\"0.00000000000001\").mul(decimal(\"0.00000000000001\")).cmp(decimal(\"0\")); }
";
    let wasm = tsw::compile(src).expect("compiles").wasm;
    for (engine, call) in ENGINES {
        for name in ["zero", "big", "inexact", "negative"] {
            assert!(call(&wasm, name).is_err(), "{engine}: {name} should stop");
        }
        assert_eq!(call(&wasm, "fine"), Ok(1), "{engine}: fine");
    }
}

#[test]
fn to_fixed_digits_are_checked_when_compiling() {
    for (on, arg, rule) in [
        ("decimal(\"1\")", "-1", "to-fixed-digits"),
        ("decimal(\"1\")", "29", "to-fixed-digits"),
        ("decimal(\"1\")", "2.5", "to-fixed-digits"),
        ("decimal(\"1\")", "d", "to-fixed-literal"),
        ("decimal(\"1\")", "d + 1", "to-fixed-literal"),
        ("toF64(d)", "-1", "to-fixed-digits"),
        ("toF64(d)", "29", "to-fixed-digits"),
        ("toF64(d)", "2.5", "to-fixed-digits"),
        ("toF64(d)", "d", "to-fixed-literal"),
        ("toF64(d)", "d % 20", "to-fixed-literal"),
        ("decimal(\"1\")", "places(d)", "to-fixed-literal"),
        ("toF64(d)", "places(d)", "to-fixed-literal"),
    ] {
        let src = format!(
            "export function shown(d: i64): i64 {{ return {on}.toFixed({arg}).length; }}\n"
        );
        let Err(e) = tsw::compile(&src) else {
            panic!("toFixed({arg}) compiles");
        };
        assert_eq!(e.rule, Some(rule), "{on}.toFixed({arg}): {}", e.msg);
    }
}

#[test]
fn places_is_checked_when_compiling() {
    for (body, rule) in [
        (
            "const p = places(d); return toF64(d).toFixed(p).length;",
            Some("to-fixed-literal"),
        ),
        (
            "const p = places(d); return decimal(\"1\").toFixed(p).length;",
            Some("to-fixed-literal"),
        ),
        (
            "const p = places(d); if (p === null) { return 0; } return p + 1;",
            Some("type-mismatch"),
        ),
        (
            "const p = places(d); if (p === null) { return 0; } return p < 3 ? 1 : 0;",
            Some("type-mismatch"),
        ),
        (
            "const p = places(d); const q = places(d); if (p === null || q === null) { return 0; } return p === q ? 1 : 0;",
            Some("comparable-values"),
        ),
        (
            "const p: Places = 3; return decimal(\"1\").toFixed(p).length;",
            Some("type-mismatch"),
        ),
        (
            "return places(d, 1) === null ? 0 : 1;",
            Some("argument-count"),
        ),
        ("return places() === null ? 0 : 1;", Some("argument-count")),
    ] {
        let src = format!("export function shown(d: i64): i64 {{ {body} }}\n");
        let Err(e) = tsw::compile(&src) else {
            panic!("`{body}` compiles");
        };
        assert_eq!(e.rule, rule, "`{body}`: {}", e.msg);
    }
    for src in [
        "export function f(p: Places): string { return decimal(\"1\").toFixed(p); }\n",
        "export function f(n: i64): Places | null { return places(n); }\n",
        "export type Row = { p: Places };\nexport function f(r: Row): i64 { return 0; }\n",
    ] {
        if let Err(e) = tsw::compile(src) {
            panic!("`{src}` does not compile: {}", e.msg);
        }
    }
}

fn places_program(values: &[&str]) -> (String, Vec<String>) {
    let mut src = String::from(
        "function at(d: decimal, n: i64): string {\n  const p = places(n);\n  if (p === null) {\n    return \"none\";\n  }\n  return `${p}:${d.toFixed(p)}`;\n}\n",
    );
    let mut want = Vec::new();
    for (k, v) in values.iter().enumerate() {
        let _ = writeln!(
            src,
            "export function value{k}(n: i64): string {{ return at({}, n); }}",
            lit(v)
        );
        for n in -3_i64..=31 {
            want.push(match u32::try_from(n) {
                Ok(m) if m <= 28 => format!("{m}:{}", fixed(d(v), m)),
                _ => "none".to_owned(),
            });
        }
    }
    let _ = writeln!(src, "export function check(): i64 {{\n  let i: i64 = 0;");
    for k in 0..values.len() {
        let _ = writeln!(
            src,
            "  for (let n: i64 = -3; n <= 31; n += 1) {{\n    i += 1;\n    if (value{k}(n) !== (WANT[i - 1] ?? \"\")) {{\n      return i;\n    }}\n  }}"
        );
    }
    src.push_str("  return 0;\n}\n");
    let list = want
        .iter()
        .map(|w| format!("\"{w}\""))
        .collect::<Vec<_>>()
        .join(", ");
    (src.replace("WANT", &format!("[{list}]")), want)
}

#[test]
fn places_to_fixed_matches_rust_decimal_on_both_engines() {
    let values = [
        "2",
        "-0.001",
        "2.345",
        "9.995",
        "12.3456",
        "-1.239",
        "0",
        "79228162514264337593543950335",
        "0.0000000000000000000000000001",
    ];
    let (src, want) = places_program(&values);
    let wasm = tsw::compile(&src).expect("compiles").wasm;
    for (engine, call) in ENGINES {
        let at = call(&wasm, "check").unwrap_or_else(|e| panic!("{engine}: stopped: {e}"));
        assert_eq!(
            at,
            0,
            "{engine}: case {at} is not {}",
            want.get(at.max(1) as usize - 1).map_or("?", String::as_str)
        );
    }
}
