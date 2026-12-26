use tsw_host::{Engine, Host, Program};

type One = (&'static str, fn(f64) -> f64, u64);
type Two = (&'static str, fn(f64, f64) -> f64, u64);

const ONES: [One; 19] = [
    ("acos", libm::acos, 0),
    ("acosh", acosh, 0),
    ("asin", libm::asin, 0),
    ("asinh", libm::asinh, 0),
    ("atan", libm::atan, 0),
    ("atanh", libm::atanh, 0),
    ("cbrt", libm::cbrt, 1),
    ("cos", libm::cos, 1),
    ("cosh", cosh, 0),
    ("exp", exp, 0),
    ("expm1", libm::expm1, 0),
    ("log", libm::log, 0),
    ("log10", libm::log10, 0),
    ("log1p", libm::log1p, 0),
    ("log2", libm::log2, 0),
    ("sin", libm::sin, 1),
    ("sinh", libm::sinh, 0),
    ("tan", libm::tan, 1),
    ("tanh", libm::tanh, 0),
];
const TWOS: [Two; 3] = [
    ("atan2", libm::atan2, 0),
    ("hypot", libm::hypot, 1),
    ("pow", libm::pow, 0),
];
const EDGES: [f64; 37] = [
    0.0,
    -0.0,
    1.0,
    -1.0,
    0.5,
    -0.5,
    2.0,
    -2.0,
    3.0,
    -3.0,
    10.0,
    1000.0,
    1e15,
    1e22,
    -1e22,
    0.1,
    -0.7,
    std::f64::consts::FRAC_PI_4,
    std::f64::consts::FRAC_PI_2,
    std::f64::consts::PI,
    std::f64::consts::TAU,
    1_647_099.5,
    709.782_712_893_384,
    709.8,
    -745.133_219_101_941_1,
    -745.2,
    710.475_860_073_943_9,
    5e-324,
    -5e-324,
    2.225_073_858_507_201_4e-308,
    1e-300,
    f64::MAX,
    f64::MIN,
    f64::INFINITY,
    f64::NEG_INFINITY,
    f64::NAN,
    6_381_956_970_095_103.0 * 9.671_406_556_917_033e24,
];

fn acosh(x: f64) -> f64 {
    if x < 1.0 { f64::NAN } else { libm::acosh(x) }
}

fn exp(x: f64) -> f64 {
    if x == 1.0 {
        std::f64::consts::E
    } else {
        libm::exp(x)
    }
}

fn cosh(x: f64) -> f64 {
    if x.abs() == 1.0 {
        0.5 * (exp(1.0) + 1.0 / exp(1.0))
    } else {
        libm::cosh(x)
    }
}

struct Rng(u64);

impl Rng {
    fn bits(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn unit(&mut self) -> f64 {
        (self.bits() >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    }

    fn number(&mut self) -> f64 {
        let u = self.unit();
        match self.bits() % 8 {
            0 => f64::from_bits(self.bits()),
            1 => u * 1e6,
            2 => u * 700.0,
            3 => u * 1e-5,
            4 => (u * 60.0).round(),
            5 => 1.0 + u * 1e-6,
            6 => u,
            _ => u * 10.0,
        }
    }
}

fn apart(a: f64, b: f64) -> u64 {
    if a.is_nan() && b.is_nan() {
        return 0;
    }
    if a.is_nan() || b.is_nan() || a.is_sign_negative() != b.is_sign_negative() {
        return u64::MAX;
    }
    a.to_bits().abs_diff(b.to_bits())
}

fn programs(src: &str, run: impl Fn(&mut Program<()>)) {
    let out = tsw::compile(src).unwrap_or_else(|e| panic!("compile: {e:?}"));
    for e in Engine::ALL {
        let mut p = Host::<()>::new(*e).instantiate(&out, ()).unwrap();
        run(&mut p);
    }
}

#[test]
fn functions_of_one_number_match_their_source() {
    let src: String = ONES
        .iter()
        .map(|(name, ..)| {
            format!("export function {name}(x: number): number {{ return Math.{name}(x); }}\n")
        })
        .collect();
    programs(&src, |p| {
        let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
        let inputs: Vec<f64> = (0..3000).map(|_| rng.number()).chain(EDGES).collect();
        let mut wrong = vec![];
        for (name, f, allowed) in ONES {
            for &x in &inputs {
                let got: f64 = p.call(name, (x,)).unwrap();
                let (want, off) = (f(x), apart(got, f(x)));
                if off > allowed {
                    wrong.push(format!("{name}({x:e}): {got:e}, not {want:e}"));
                }
            }
        }
        let few: Vec<&String> = wrong.iter().take(9).collect();
        assert!(wrong.is_empty(), "{} are wrong: {few:#?}", wrong.len());
    });
}

#[test]
fn functions_of_two_numbers_match_their_source() {
    let src: String = TWOS
        .iter()
        .map(|(name, ..)| {
            format!(
                "export function {name}(x: number, y: number): number {{ return Math.{name}(x, y); }}\n"
            )
        })
        .collect();
    programs(&src, |p| {
        let mut rng = Rng(0x2545_f491_4f6c_dd1d);
        let mut inputs: Vec<(f64, f64)> = (0..6000).map(|_| (rng.number(), rng.number())).collect();
        inputs.extend(EDGES.iter().flat_map(|x| EDGES.map(|y| (*x, y))));
        let mut wrong = vec![];
        for (name, f, allowed) in TWOS {
            for &(x, y) in &inputs {
                let got: f64 = p.call(name, (x, y)).unwrap();
                let one = name == "pow" && (y.is_nan() || y.is_infinite() && x.abs() == 1.0);
                let want = if one { f64::NAN } else { f(x, y) };
                let off = apart(got, want);
                if off > allowed {
                    wrong.push(format!("{name}({x:e}, {y:e}): {got:e}, not {want:e}"));
                }
            }
        }
        let few: Vec<&String> = wrong.iter().take(9).collect();
        assert!(wrong.is_empty(), "{} are wrong: {few:#?}", wrong.len());
    });
}
