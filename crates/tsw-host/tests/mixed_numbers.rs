use tsw::TrapKind;
use tsw_host::{Engine, Error, Host, Program, Stop};

const PROGRAM: &str = "\
export function rest(a: number, b: number): number { return a % b; }
export function single(a: f32, b: f32): f32 { return a % b; }
export function signed(n: i64): number { return n + 0.5; }
export function unsigned(n: u64): number { return n * 0.5; }
export function small(n: u32): number { return n / 4; }
export function maybe(n: i64 | null): number | null { return n; }
export function over(a: i64, b: i64): number { return a / b; }
export function top(a: i64, b: i64): i64 { return Math.max(a, b, 0) - Math.min(a, b) + Math.abs(b); }
export function sum(xs: i64[]): number { const ys: number[] = [...xs, 0.5]; return ys.reduce((a, b) => a + b, 0); }
";

const EDGES: [f64; 20] = [
    0.0,
    1.0,
    2.0,
    3.5,
    0.1,
    0.3,
    1e-7,
    5e-324,
    1e-310,
    2.225_073_858_507_201_4e-308,
    9_007_199_254_740_991.0,
    9_007_199_254_740_992.0,
    9_007_199_254_740_994.0,
    9_223_372_036_854_775_808.0,
    4_503_599_627_370_495.5,
    1e300,
    f64::MAX,
    f64::INFINITY,
    f64::NAN,
    1e19,
];

fn run(src: &str, test: impl Fn(Engine, &mut Program<()>)) {
    let out = tsw::compile(src).unwrap_or_else(|e| panic!("compile: {e:?}"));
    for e in Engine::ALL {
        let mut p = Host::<()>::new(*e)
            .instantiate(&out, ())
            .expect("instantiate");
        test(*e, &mut p);
    }
}

fn same(a: f64, b: f64) -> bool {
    a.is_nan() && b.is_nan() || a.to_bits() == b.to_bits()
}

fn next(seed: &mut u64) -> f64 {
    *seed = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    f64::from_bits(*seed ^ (*seed >> 29))
}

#[test]
fn remainder_is_exact_on_every_engine() {
    run(PROGRAM, |e, p| {
        let mut check = |a: f64, b: f64| {
            let got = p.call::<(f64, f64), f64>("rest", (a, b)).expect("runs");
            assert!(same(got, a % b), "{e:?}: {a:e} % {b:e} is {got:e}");
            let (a, b) = (a as f32, b as f32);
            let got = p.call::<(f32, f32), f32>("single", (a, b)).expect("runs");
            assert!(
                same(got.into(), (a % b).into()),
                "{e:?}: f32 {a:e} % {b:e} is {got:e}"
            );
        };
        for a in EDGES {
            for b in EDGES {
                check(a, b);
                check(-a, b);
                check(a, -b);
            }
        }
        let mut seed = 0x5eed;
        for _ in 0..3000 {
            let (a, b) = (next(&mut seed), next(&mut seed));
            check(a, b);
            check(a, a * 0.3);
            check((a.abs() % 1e6).floor(), (b.abs() % 1e3).floor());
        }
    });
}

#[test]
fn a_whole_number_past_the_exact_range_stops_the_program() {
    const EXACT: i64 = 1 << 53;
    run(PROGRAM, |e, p| {
        let stops = |r: Result<f64, Error>, line: usize| match r {
            Err(Error::Trap(t)) => {
                assert_eq!(t.stop, Stop::Guest(TrapKind::Convert), "{e:?}");
                assert_eq!(t.site.as_ref().map(|s| s.line), Some(line), "{e:?}");
            }
            r => panic!("{e:?}: expected a stop, got {r:?}"),
        };
        let mut signed = |n: i64| p.call::<(i64,), f64>("signed", (n,));
        for n in [EXACT, -EXACT, EXACT - 1, 0, -1] {
            assert_eq!(signed(n).expect("exact"), n as f64 + 0.5, "{e:?}: {n}");
        }
        for n in [EXACT + 1, -EXACT - 1, i64::MAX, i64::MIN] {
            stops(signed(n), 3);
        }
        let mut unsigned = |n: u64| p.call::<(u64,), f64>("unsigned", (n,));
        assert_eq!(unsigned(EXACT as u64).expect("exact"), EXACT as f64 * 0.5);
        for n in [EXACT as u64 + 1, 1 << 63, u64::MAX] {
            stops(unsigned(n), 4);
        }
        let small = p.call::<(u32,), f64>("small", (u32::MAX,));
        assert_eq!(small.expect("exact"), f64::from(u32::MAX) / 4.0);
        let mut maybe = |n: Option<i64>| p.call::<(Option<i64>,), Option<f64>>("maybe", (n,));
        assert_eq!(maybe(None).expect("runs"), None);
        assert_eq!(maybe(Some(-3)).expect("runs"), Some(-3.0));
        assert!(maybe(Some(EXACT + 1)).is_err(), "{e:?}");
    });
}

#[test]
fn whole_numbers_divide_and_compare_by_value() {
    run(PROGRAM, |e, p| {
        let mut over = |a: i64, b: i64| p.call::<(i64, i64), f64>("over", (a, b)).expect("runs");
        assert_eq!(over(1, 2), 0.5, "{e:?}");
        assert_eq!(over(1, 0), f64::INFINITY, "{e:?}");
        assert!(over(0, 0).is_nan(), "{e:?}");
        let mut top = |a: i64, b: i64| p.call::<(i64, i64), i64>("top", (a, b));
        assert_eq!(top(3, -4).expect("runs"), 11, "{e:?}");
        assert_eq!(top(i64::MAX, 0).expect("runs"), i64::MAX, "{e:?}");
        assert!(top(0, i64::MIN).is_err(), "{e:?}");
        let sum = p.call::<(Vec<i64>,), f64>("sum", (vec![1, 2, 3],));
        assert_eq!(sum.expect("runs"), 6.5, "{e:?}");
    });
}

fn first_error(src: &str) -> (usize, usize, Option<&'static str>, Option<String>) {
    let e = tsw::compile(src).err().expect("refused");
    let fixed = e.fix.as_ref().and_then(|f| f.apply(src));
    (e.line, e.col, e.rule, fixed)
}

#[test]
fn a_number_goes_into_a_whole_number_only_through_a_conversion() {
    let cases = [
        (
            "export function f(x: number): i64 { return x; }",
            "no-mixed-numbers",
            Some("export function f(x: number): i64 { return toI64(x); }"),
        ),
        (
            "export function f(n: i64): i64 { return n / 2; }",
            "int-division",
            Some("export function f(n: i64): i64 { return idiv(n, 2); }"),
        ),
        (
            "export function f(n: i64): i64 { let x: i64 = n; x += 0.5; return x; }",
            "no-mixed-numbers",
            None,
        ),
        (
            "export function f(n: i64): i64 { let x = n; x /= 2; return x; }",
            "no-mixed-numbers",
            Some("export function f(n: i64): i64 { let x = n; x /= 2; return toI64(x); }"),
        ),
        (
            "export function f(xs: i64[]): number { const ys: number[] = xs; return ys.length; }",
            "type-mismatch",
            None,
        ),
        ("function f(): i64 { return 010; }", "valid-syntax", None),
    ];
    for (src, rule, fixed) in cases {
        let (line, _, got, fix) = first_error(src);
        assert_eq!((line, got), (1, Some(rule)), "{src}");
        assert_eq!(fix.as_deref(), fixed, "{src}");
    }
}

#[test]
fn an_untyped_number_is_a_number_from_its_first_line() {
    let src = "\
function show(n: i64): string { return `${n}`; }
export function f(): string {
  let n = 1;
  const text = show(n);
  n += 0.5;
  return text;
}
";
    let (line, col, rule, _) = first_error(src);
    assert_eq!((line, col, rule), (4, 21, Some("no-mixed-numbers")));
}
