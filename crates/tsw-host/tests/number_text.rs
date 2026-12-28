use tsw_host::{Engine, Error, Host, Program, Stop};

struct Rng(u64);

impl Rng {
    fn bits(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn number(&mut self) -> f64 {
        loop {
            let x = f64::from_bits(self.bits());
            if x.is_finite() {
                return x;
            }
        }
    }
}

fn programs(src: &str, run: impl Fn(&mut Program<()>)) {
    let out = tsw::compile(src).unwrap_or_else(|e| panic!("compile: {e:?}"));
    for e in Engine::ALL {
        let mut p = Host::<()>::new(*e).instantiate(&out, ()).unwrap();
        run(&mut p);
    }
}

fn with_sign(text: &str) -> String {
    let (digits, power) = text.split_once('e').unwrap();
    let sign = if power.starts_with('-') { "" } else { "+" };
    format!("{digits}e{sign}{power}")
}

fn in_base(mut n: u128, base: u32) -> String {
    let mut out = vec![];
    while n > 0 || out.is_empty() {
        out.push(char::from_digit((n % u128::from(base)) as u32, base).unwrap());
        n /= u128::from(base);
    }
    out.iter().rev().collect()
}

#[test]
fn digits_of_any_number_are_exact() {
    let src = "
export function digits(x: number, count: i64): string { return x.toExponential(count); }
export function shortest(x: number): string { return x.toExponential(); }
export function precise(x: number): string { return x.toPrecision(100); }
";
    programs(src, |p| {
        let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
        for i in 0..2000_usize {
            let x = rng.number();
            let count = i % 101;
            let got: String = p.call("digits", (x, count as i64)).unwrap();
            assert_eq!(got, with_sign(&format!("{x:.count$e}")), "{x:e}");
            let got: String = p.call("shortest", (x,)).unwrap();
            assert_eq!(got, with_sign(&format!("{x:e}")));
        }
        let got: String = p.call("precise", (0.1,)).unwrap();
        assert_eq!(got, format!("{:.100}", 0.1));
        let got: String = p.call("precise", (f64::MAX,)).unwrap();
        assert_eq!(got, with_sign(&format!("{:.99e}", f64::MAX)));
    });
}

#[test]
fn whole_numbers_in_a_base_are_exact_at_any_size() {
    let src = "
export function wide(x: number, base: i64): string { return x.toString(base); }
export function signed(x: i64, base: i64): string { return x.toString(base); }
export function unsigned(x: u64, base: i64): string { return x.toString(base); }
export function small(x: i8): string { return x.toString(2); }
";
    programs(src, |p| {
        let mut rng = Rng(0x2545_f491_4f6c_dd1d);
        for base in 2..=36_u32 {
            let whole = rng.bits() >> 11;
            for power in [0, 7, 40, 63].into_iter().filter(|_| base != 10) {
                let n = u128::from(whole) << power;
                let got: String = p.call("wide", (n as f64, i64::from(base))).unwrap();
                assert_eq!(got, in_base(n, base), "{n} in {base}");
            }
            for n in [0, 1, -1, i64::MIN, i64::MAX, rng.bits() as i64] {
                let got: String = p.call("signed", (n, i64::from(base))).unwrap();
                let sign = if n < 0 { "-" } else { "" };
                assert_eq!(
                    got,
                    sign.to_owned() + &in_base(u128::from(n.unsigned_abs()), base)
                );
            }
            for n in [0, u64::MAX, 1 << 63, rng.bits()] {
                let got: String = p.call("unsigned", (n, i64::from(base))).unwrap();
                assert_eq!(got, in_base(u128::from(n), base));
            }
        }
        let got: String = p.call("small", (-128_i8,)).unwrap();
        assert_eq!(got, "-10000000");
        let got: String = p.call("wide", (f64::MAX, 16_i64)).unwrap();
        assert_eq!(got, format!("fffffffffffff8{}", "0".repeat(242)));
        let got: String = p.call("wide", (5e-324, 2_i64)).unwrap();
        assert_eq!(got, format!("0.{}1", "0".repeat(1073)));
    });
}

#[test]
fn a_count_out_of_range_stops_the_program() {
    let src = "
export function base(x: number, n: i64): string { return x.toString(n); }
export function whole(x: i64, n: i64): string { return x.toString(n); }
export function unsigned(x: u64, n: i64): string { return x.toString(n); }
export function digits(x: number, n: i64): string { return x.toPrecision(n); }
export function power(x: number, n: i64): string { return x.toExponential(n); }
export function fixed(x: number, n: i64): string { return x.toFixed(n); }
export function money(x: number, n: i64): string { return decimal(\"7.5\").toFixed(n) + x.toFixed(0); }
";
    programs(src, |p| {
        let mut stops = |name: &str, n: i64| {
            let e = match name {
                "whole" => p.call::<_, String>(name, (7_i64, n)),
                "unsigned" => p.call::<_, String>(name, (u64::MAX, n)),
                _ => p.call::<_, String>(name, (7.5, n)),
            };
            match e {
                Err(Error::Trap(t)) => {
                    assert_eq!(t.stop, Stop::Guest(tsw::TrapKind::Assert), "{name}({n})");
                    assert!(t.site.is_some(), "{name}({n})");
                }
                other => panic!("{name}({n}): {other:?}"),
            }
        };
        for n in [1, 37, -5, i64::MIN, i64::MAX] {
            stops("base", n);
            stops("whole", n);
            stops("unsigned", n);
        }
        for n in [0, 101, -1, i64::MAX] {
            stops("digits", n);
        }
        for n in [-1, 29, i64::MIN, i64::MAX] {
            stops("fixed", n);
            stops("money", n);
        }
        for n in [-1, 101, i64::MIN] {
            stops("power", n);
        }
    });
}
