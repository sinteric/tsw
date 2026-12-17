use std::fmt::Write as _;

const EDGES: [f64; 34] = [
    0.0,
    -0.0,
    0.5,
    1.5,
    2.5,
    -2.5,
    0.125,
    -0.125,
    1.005,
    1.015,
    0.1,
    0.3,
    1e-7,
    -1.2345e-7,
    5e-324,
    2.225_073_858_507_201_4e-308,
    0.999_999_999_999_999_9,
    9.5,
    99.995,
    123_456_789.123_456_79,
    4_503_599_627_370_495.5,
    9_007_199_254_740_992.0,
    1e20,
    9.999_999_999_999_999e20,
    5e-29,
    -5e-29,
    1.5e-28,
    4.999_999_999_999_999e-29,
    0.000_000_000_000_000_000_000_000_000_5,
    1e-28,
    0.000_000_000_000_000_000_000_000_015,
    1234.5678,
    -0.0001,
    0.999_999_999_999_999_999_999_999_999_99,
];

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }

    fn value(&mut self) -> f64 {
        let m = (self.next() << 22) ^ self.next();
        let unit = (m & ((1 << 53) - 1)) as f64 / (1_u64 << 53) as f64;
        let e = (self.next() % 51) as i32 - 30;
        let x = unit * 10_f64.powi(e);
        if self.next().is_multiple_of(3) { -x } else { x }
    }
}

fn exact(x: f64) -> (String, String) {
    let s = format!("{:.1100}", x.abs());
    let (int, frac) = s.split_once('.').expect("a point");
    (int.to_owned(), frac.to_owned())
}

fn is_tie(x: f64, n: usize) -> bool {
    let (_, frac) = exact(x);
    frac.as_bytes()[n] == b'5' && frac[n + 1..].bytes().all(|b| b == b'0')
}

fn js_fixed(x: f64, n: usize) -> String {
    let (int, frac) = exact(x);
    let mut digits: Vec<u8> = int.bytes().chain(frac.bytes().take(n)).collect();
    if frac.as_bytes()[n] >= b'5' {
        let mut at = digits.len();
        loop {
            if at == 0 {
                digits.insert(0, b'1');
                break;
            }
            at -= 1;
            if digits[at] == b'9' {
                digits[at] = b'0';
            } else {
                digits[at] += 1;
                break;
            }
        }
    }
    let split = digits.len() - n;
    let mut out = String::new();
    if x < 0.0 {
        out.push('-');
    }
    out.push_str(std::str::from_utf8(&digits[..split]).expect("digits"));
    if n > 0 {
        out.push('.');
        out.push_str(std::str::from_utf8(&digits[split..]).expect("digits"));
    }
    out
}

fn literal(x: f64) -> String {
    let s = format!("{x:e}");
    if s.contains('.') {
        s
    } else {
        s.replacen('e', ".0e", 1)
    }
}

fn values() -> Vec<f64> {
    let mut rng = Rng(0x00f1_0a7f_1bed);
    let mut out = EDGES.to_vec();
    while out.len() < 400 {
        out.push(rng.value());
    }
    out
}

fn program(values: &[f64]) -> String {
    let mut src = String::from(
        "function at(x: f64, n: i64): string {\n  const p = places(n);\n  if (p === null) {\n    return \"none\";\n  }\n  return x.toFixed(p);\n}\n",
    );
    for (k, x) in values.iter().enumerate() {
        let want = (0..=28)
            .map(|n| format!("\"{}\"", js_fixed(*x, n)))
            .collect::<Vec<_>>()
            .join(", ");
        let _ = writeln!(
            src,
            "function value{k}(): i64 {{\n  const want = [{want}];\n  for (let n: i64 = 0; n <= 28; n += 1) {{\n    if (at({}, n) !== (want[n] ?? \"\")) {{\n      return n + 1;\n    }}\n  }}\n  return 0;\n}}",
            literal(*x)
        );
    }
    src.push_str("export function check(): i64 {\n");
    for k in 0..values.len() {
        let _ = writeln!(
            src,
            "  const at{k} = value{k}();\n  if (at{k} !== 0) {{\n    return {k} * 100 + at{k};\n  }}"
        );
    }
    src.push_str("  return 0;\n}\n");
    src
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
fn reference_matches_rust_format_except_at_exact_ties() {
    for x in values() {
        if x == 0.0 && x.is_sign_negative() {
            continue;
        }
        for n in 0..=28 {
            if !is_tie(x, n) {
                assert_eq!(js_fixed(x, n), format!("{x:.n$}"), "{x:e} to {n} digits");
            }
        }
    }
    assert_eq!(js_fixed(2.5, 0), "3");
    assert_eq!(format!("{:.0}", 2.5), "2");
    assert_eq!(js_fixed(0.125, 2), "0.13");
    assert_eq!(js_fixed(-0.0001, 2), "-0.00");
}

#[test]
fn f64_to_fixed_matches_the_exact_value_on_both_engines() {
    let values = values();
    let wasm = tsw::compile(&program(&values)).expect("compiles").wasm;
    for (engine, call) in ENGINES {
        let at = call(&wasm, "check").unwrap_or_else(|e| panic!("{engine}: stopped: {e}"));
        if at != 0 {
            let x = values[usize::try_from(at / 100).expect("an index")];
            let n = usize::try_from(at % 100 - 1).expect("a count");
            panic!("{engine}: {x:e}.toFixed({n}) is not {}", js_fixed(x, n));
        }
    }
}
