use harness::{Checker, Value};

const SHOW: &str = "export function show(x: f64): string {\n  return `${x}`;\n}\n";

fn next(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

fn floats() -> Vec<f64> {
    let mut out = vec![
        0.0,
        -0.0,
        1.0,
        -1.0,
        0.1,
        0.2,
        0.3,
        1.5,
        100.0,
        1e21,
        1e20,
        123_456_789_012_345_680_000.0,
        1e-6,
        1e-7,
        1.234_5e-7,
        5e-324,
        f64::MIN_POSITIVE,
        f64::MAX,
        f64::MIN,
        f64::EPSILON,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
        9_007_199_254_740_993.0,
        2f64.powi(63),
        1.0 / 3.0,
        2.0 / 3.0,
        5e-310,
        1.797_693_134_862_315_7e308,
    ];
    for p in -330..310 {
        out.push(10f64.powi(p));
        out.push(-(2f64.powi(p)));
    }
    let mut s = 0x9e37_79b9_7f4a_7c15;
    for _ in 0..3000 {
        out.push(f64::from_bits(next(&mut s)));
        let digits = next(&mut s) % 1_000_000_000_000;
        let scale = i32::try_from(next(&mut s) % 40).unwrap_or(0) - 20;
        out.push(digits as f64 * 10f64.powi(scale));
    }
    out
}

#[test]
fn f64_text_matches_node() {
    let mut c = Checker::new().expect("node and wasmtime start");
    let xs = floats();
    let args = |_: &harness::Export| {
        xs.iter()
            .map(|x| vec![Value::F64(x.to_bits())])
            .collect::<Vec<_>>()
    };
    let r = c.check_with(SHOW, &args).map_err(|m| m.what).unwrap();
    assert_eq!(r.calls, xs.len());
}
