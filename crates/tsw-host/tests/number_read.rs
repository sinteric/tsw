use tsw_host::{Engine, Host, Program};

const SRC: &str = "
export function read(s: string): number | null {
  return parseF64(s);
}
export function single(s: string): f32 | null {
  const r = parseJson<f32>(s);
  return r.ok ? r.value : null;
}
";

struct Rng(u64);

impl Rng {
    fn bits(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.bits() % n
    }

    fn number(&mut self) -> f64 {
        loop {
            let x = f64::from_bits(self.bits() >> 1);
            if x < 1e308 {
                return x;
            }
        }
    }

    fn near_one(&mut self) -> f64 {
        let power = 1023 - 60 + self.below(140);
        f64::from_bits((power << 52) | (self.bits() >> 12))
    }

    fn single(&mut self) -> f32 {
        loop {
            let x = f32::from_bits((self.bits() >> 33) as u32);
            if x < 1e38 {
                return x;
            }
        }
    }
}

fn programs(run: impl Fn(&mut Program<()>)) {
    let out = tsw::compile(SRC).unwrap_or_else(|e| panic!("compile: {e:?}"));
    for e in Engine::ALL {
        let mut p = Host::<()>::new(*e).instantiate(&out, ()).unwrap();
        run(&mut p);
    }
}

fn trimmed(text: &str) -> &str {
    text.trim_end_matches('0').trim_end_matches('.')
}

fn halfway(low: f64, high: f64) -> String {
    let [low, high] = [low, high].map(|x| format!("{x:0>1500.1100}"));
    let mut carry = 0;
    let mut sum: Vec<u8> = low
        .bytes()
        .zip(high.bytes())
        .rev()
        .map(|(a, b)| {
            if a == b'.' {
                return a;
            }
            let digit = a - b'0' + b - b'0' + carry;
            carry = digit / 10;
            digit % 10
        })
        .collect();
    sum.reverse();
    let mut rest = 0;
    let half: String = sum
        .iter()
        .map(|&digit| {
            if digit == b'.' {
                return '.';
            }
            let whole = rest * 10 + digit;
            rest = whole % 2;
            char::from(b'0' + whole / 2)
        })
        .collect();
    let half = trimmed(half.trim_start_matches('0'));
    if half.starts_with('.') {
        format!("0{half}")
    } else {
        half.to_owned()
    }
}

fn beside(rng: &mut Rng, half: String) -> String {
    match rng.below(3) {
        0 => half,
        1 if half.contains('.') => format!("{half}{}1", "0".repeat(rng.below(30) as usize)),
        _ => {
            let (rest, last) = half.split_at(half.len() - 1);
            match last.parse::<u8>().unwrap() {
                0 => half,
                digit => format!("{rest}{}9", digit - 1),
            }
        }
    }
}

fn is_whole(text: &str) -> bool {
    !text.contains(['.', 'e'])
}

fn read_f64(text: &str) -> Option<f64> {
    let x: f64 = text.parse().unwrap();
    let kept = !is_whole(text) || format!("{x}") == text;
    (x.is_finite() && kept).then_some(x)
}

fn read_f32(text: &str) -> Option<f32> {
    let x: f32 = text.parse().unwrap();
    let kept = !is_whole(text) || format!("{x}") == text;
    (x.is_finite() && kept).then_some(x)
}

fn texts() -> Vec<String> {
    let mut all: Vec<String> = [
        "0",
        "0.0",
        "-0.0e5",
        "5e-324",
        "2.5e-324",
        "4.9e-324",
        "2.4703282292062327e-324",
        "2.4703282292062328e-324",
        "1.7976931348623157e308",
        "1.7976931348623158e308",
        "1.7976931348623159e308",
        "1e309",
        "1e-400",
        "1e99999999999999999999",
        "1e-99999999999999999999",
        "0e99999999999999999999",
        "9007199254740992",
        "9007199254740993",
        "1000000000000000000000",
        "123456789012345680000",
        "2.2250738585072011e-308",
        "2.2250738585072014e-308",
        "1e23",
        "8.5e22",
        "0.30000000000000004",
        "7.038531e-26",
        "16777216",
        "16777217",
        "3.4028235e38",
        "3.4028236e38",
        "1.4e-45",
        "7e-46",
        "7.1e-46",
        "1.000000059604644775390625",
        "1.00000005960464477539062500000001",
    ]
    .map(str::to_owned)
    .to_vec();
    all.push(format!("0.{}1e1000", "0".repeat(1000)));
    all.push(format!("1{}e-1000", "0".repeat(1000)));
    all.push("9".repeat(900));
    all.push(format!("0.{}", "9".repeat(900)));
    all.push(format!("0.{}5", "0".repeat(5000)));
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    for _ in 0..1000 {
        let (x, near, small) = (rng.number(), rng.near_one(), rng.single());
        let next = f64::from_bits(near.to_bits() + 1);
        let half = halfway(near, next);
        let after = f64::from(f32::from_bits(small.to_bits() + 1));
        let half_single = halfway(f64::from(small), after);
        all.extend([
            format!("{x:e}"),
            format!("{near}"),
            format!("{small:e}"),
            format!("{near:.*}", rng.below(30) as usize),
            format!("{x:.*e}", rng.below(40) as usize),
            format!("{}e{}", rng.bits(), rng.below(700) as i64 - 350),
            format!("{}", rng.bits() >> rng.below(60)),
            beside(&mut rng, half),
            beside(&mut rng, half_single),
        ]);
    }
    all
}

#[test]
fn a_text_reads_as_the_nearest_number() {
    let texts = texts();
    programs(|p| {
        for t in &texts {
            let got: Option<f64> = p.call("read", (t.clone(),)).unwrap();
            assert_eq!(got.map(f64::to_bits), read_f64(t).map(f64::to_bits), "{t}");
            let got: Option<f32> = p.call("single", (t.clone(),)).unwrap();
            assert_eq!(got.map(f32::to_bits), read_f32(t).map(f32::to_bits), "{t}");
        }
    });
}

#[test]
fn other_texts_are_no_number() {
    programs(|p| {
        for t in [
            "", "-", "+", ".", "-.", "e5", ".e5", "1e", "1e+", "1e-", "1.2.3", "1x", "x", " 1",
            "1 ", "1e5.0", "--1", "0x10", "Infinity", "NaN", "1,0", "１",
        ] {
            let got: Option<f64> = p.call("read", (t.to_owned(),)).unwrap();
            assert_eq!(got, None, "{t}");
        }
        for (t, want) in [(".5", 0.5), ("5.", 5.0), ("+5.e3", 5000.0), ("0012", 12.0)] {
            let got: Option<f64> = p.call("read", (t.to_owned(),)).unwrap();
            assert_eq!(got, Some(want), "{t}");
        }
    });
}
