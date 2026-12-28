use std::fmt::Write as _;

struct Gen<'a> {
    bytes: &'a [u8],
    at: usize,
    out: String,
    texts: Vec<String>,
    counts: Vec<String>,
    fresh: usize,
    wide: bool,
}

const SHORT: [&str; 10] = ["", "a", "l", ",", " ", "나", "ab", "가나", "é", "$&"];
const WIDE: [&str; 4] = ["😀", "a😀", "😀나😀", "x"];
const READ: &str = "function read(s: string): string {
  try {
    return decodeURIComponent(s);
  } catch (e) {
    return e instanceof URIError ? e.message : \"other\";
  }
}

";

pub fn generate_texts(bytes: &[u8]) -> String {
    let mut g = Gen {
        bytes,
        at: 0,
        out: READ.to_owned(),
        texts: vec![],
        counts: vec![],
        fresh: 0,
        wide: false,
    };
    g.wide = g.pick(4) == 0;
    for k in 0..=g.pick(3) {
        g.function(k);
    }
    g.out
}

impl Gen<'_> {
    fn pick(&mut self, n: usize) -> usize {
        let b = self.bytes.get(self.at).copied().unwrap_or(0);
        self.at += 1;
        usize::from(b) % n.max(1)
    }

    fn name(&mut self, prefix: &str) -> String {
        self.fresh += 1;
        format!("{prefix}{}", self.fresh)
    }

    fn function(&mut self, k: usize) {
        self.texts = vec!["s".to_owned(), "t".to_owned()];
        self.counts = vec!["i".to_owned(), "j".to_owned()];
        let _ = write!(
            self.out,
            "export function f{k}(s: string, t: string, i: i64, j: i64): string {{\n  let out = \"\";\n"
        );
        for _ in 0..2 + self.pick(6) {
            self.stmt();
        }
        self.out.push_str("  return out;\n}\n\n");
    }

    fn stmt(&mut self) {
        match self.pick(7) {
            0 => {
                let v = self.name("s");
                let x = self.text(2);
                let _ = writeln!(self.out, "  const {v} = {x};");
                self.texts.push(v);
            }
            1 => {
                let v = self.name("n");
                let x = self.count(2);
                let _ = writeln!(self.out, "  const {v} = {x};");
                self.counts.push(v);
            }
            2 => self.each_character(),
            3 => self.grown(),
            _ => {
                let x = match self.pick(4) {
                    0 | 1 => self.text(3),
                    2 => self.count(3),
                    _ => self.test(3),
                };
                let _ = writeln!(self.out, "  out += `|${{{x}}}`;");
            }
        }
    }

    fn each_character(&mut self) {
        let (c, of) = (self.name("c"), self.text(1));
        let _ = writeln!(self.out, "  for (const {c} of {of}) {{");
        if self.pick(2) == 0 {
            let test = self.test(1);
            let jump = ["continue", "break"][self.pick(2)];
            let _ = writeln!(self.out, "    if ({test}) {{\n      {jump};\n    }}");
        }
        self.texts.push(c.clone());
        let x = self.text(1);
        let _ = writeln!(self.out, "    out += {c} + {x};\n  }}");
        self.texts.pop();
    }

    fn grown(&mut self) {
        let (g, h, seen, k) = (
            self.name("g"),
            self.name("h"),
            self.name("seen"),
            self.name("k"),
        );
        let (start, rounds) = (self.part(), self.pick(7));
        let _ = write!(
            self.out,
            "  let {g} = {start};\n  let {h} = \"\";\n  const {seen}: string[] = [];\n  for (let {k} = 0; {k} < {rounds}; {k} += 1) {{\n"
        );
        for _ in 0..2 + self.pick(5) {
            let x = self.part();
            let s = match self.pick(12) {
                0 => format!("{seen}.push({g});"),
                1 => format!("{h} = {g};"),
                2 => format!("if ({h}.length < 40) {h} += {g};"),
                3 => format!("if ({g}.length < 40) {g} += {h};"),
                4 => format!("{g} = {h};"),
                5 => format!("if ({g}.length % 3 === 1) {g} += {x};"),
                6 => format!("if ({g} !== {x}) {h} += {x};"),
                7 => format!("{seen}.push(({g} += {x}));"),
                8 => format!("{g} = {g} + {x} + `${{{k}}}`;"),
                9 => format!("if ({k} % 3 === 1) continue;"),
                10 => format!("if (!{g}.endsWith({x})) {h} += {h}.indexOf({x}) < 0 ? {x} : \"-\";"),
                _ => format!("{g} += {x};"),
            };
            let _ = writeln!(self.out, "    {s}");
        }
        let _ = writeln!(
            self.out,
            "  }}\n  out += `|${{{g}}},${{{h}}},${{{seen}.join(\"/\")}}`;"
        );
    }

    fn literal(&mut self) -> &'static str {
        if self.wide && self.pick(2) == 0 {
            return WIDE[self.pick(WIDE.len())];
        }
        SHORT[self.pick(SHORT.len() - 1)]
    }

    fn part(&mut self) -> String {
        if self.pick(3) == 0 {
            let k = self.pick(self.texts.len());
            return self.texts[k].clone();
        }
        format!("\"{}\"", self.literal())
    }

    fn found(&mut self) -> String {
        match self.pick(4) {
            0 => "() => \"$&\"".to_owned(),
            1 => "(x) => x.toUpperCase() + x".to_owned(),
            2 => "(x) => `<${x}>`".to_owned(),
            _ => format!("(x) => x + {}", self.part()),
        }
    }

    fn text(&mut self, d: u32) -> String {
        if d == 0 {
            return self.part();
        }
        let on = self.text(d - 1);
        match self.pick(19) {
            0 | 1 => {
                let m = ["replace", "replaceAll"][self.pick(2)];
                let (part, to) = (self.part(), self.part());
                format!("{on}.{m}({part}, {to})")
            }
            2 => {
                let m = ["replace", "replaceAll"][self.pick(2)];
                let (part, to) = (self.part(), self.found());
                format!("{on}.{m}({part}, {to})")
            }
            3 => format!("({on}[{}] ?? {})", self.spot(d - 1), self.part()),
            4 => format!("({on}.at({}) ?? {})", self.spot(d - 1), self.part()),
            5 => format!("{on}.charAt({})", self.spot(d - 1)),
            6 => format!("{on}.slice({}, {})", self.spot(0), self.spot(d - 1)),
            7 => format!("[...{on}].toReversed().join({})", self.part()),
            8 => {
                let (by, n, join) = (self.part(), self.place(), self.part());
                format!("{on}.split({by}, {n}).join({join})")
            }
            9 => format!("{on}.concat({}, {})", self.part(), self.part()),
            10 => format!(
                "String.fromCharCode({}, 97 + {})",
                self.code(),
                self.place()
            ),
            11 => format!("String.fromCodePoint({})", self.code()),
            12 => format!("({} ? {on} : {})", self.test(d - 1), self.part()),
            13 | 14 => self.number_text(),
            16 => format!("encodeURIComponent({on})"),
            17 => self.address(&on),
            _ => on,
        }
    }

    fn address(&mut self, on: &str) -> String {
        let cut = self.pick(8);
        match self.pick(4) {
            0 => format!("read({on})"),
            1 => format!("read(encodeURIComponent({on}))"),
            2 => format!("read(encodeURIComponent({on}).slice({cut}))"),
            _ => {
                let to = ["%", "%4", "%C3", "%a9"][self.pick(4)];
                format!("read(encodeURIComponent({on}).replace(\"%\", \"{to}\"))")
            }
        }
    }

    fn whole_text(&mut self) -> String {
        let (on, base) = (self.part(), self.pick(36));
        let n = self.place();
        match self.pick(3) {
            0 => format!("(parseI64({on}, 2 + {base}) ?? -1)"),
            1 => format!("(parseI64(`${{{n}}}1`, 2 + {base}) ?? -1)"),
            _ => {
                let x = self.number();
                format!("(parseI64({x}.toString(2 + {base}).slice(0, 14), 2 + {base}) ?? -1)")
            }
        }
    }

    fn number(&mut self) -> String {
        let (n, by) = (self.place(), self.pick(9) + 1);
        match self.pick(6) {
            0 => format!("({n} / {by})"),
            1 => format!("({n} * 0.{by}5 * 2 ** {})", self.pick(250)),
            2 => format!("({n} / -{by}.5 * 2 ** -{})", self.pick(250)),
            3 => format!("({n} * 1{}.25)", "0".repeat(by * 2)),
            4 => format!("(0.5 - {n})"),
            _ => format!("({n} * {by})"),
        }
    }

    fn number_text(&mut self) -> String {
        let x = self.number();
        match self.pick(8) {
            0 => format!("{x}.toString()"),
            1 | 2 => format!("{x}.toString(2 + {})", self.pick(36)),
            3 => format!("{x}.toPrecision(1 + {})", self.place()),
            4 => format!("{x}.toPrecision({})", self.pick(100) + 1),
            5 => format!("{x}.toExponential({})", self.place()),
            6 => format!("{x}.toExponential()"),
            _ => {
                let one = [
                    "sin", "cos", "tan", "atan", "asinh", "exp", "expm1", "log", "log2", "log10",
                    "log1p", "cbrt", "tanh", "sinh", "cosh", "acosh",
                ];
                let f = one[self.pick(one.len())];
                format!("Math.{f}({x}).toPrecision(9)")
            }
        }
    }

    fn place(&mut self) -> String {
        match self.pick(3) {
            0 => {
                let k = self.pick(self.counts.len());
                self.counts[k].clone()
            }
            _ => format!("{}", self.pick(9)),
        }
    }

    fn spot(&mut self, d: u32) -> String {
        let at = self.count(d);
        match self.pick(40) {
            0 => format!("({at} * 0.5)"),
            1..=5 => format!("({at} * 1.0)"),
            6..=8 => format!("({at} * -1.0)"),
            _ => at,
        }
    }

    fn code(&mut self) -> String {
        let codes = [
            "0x41", "0xe9", "0xac00", "0x1f600", "0xffff", "0x7f", "0x800",
        ];
        let n = if self.wide { codes.len() } else { 3 };
        codes[self.pick(n)].to_owned()
    }

    fn count(&mut self, d: u32) -> String {
        if d == 0 {
            return self.place();
        }
        let on = self.text(d - 1);
        match self.pick(12) {
            0 => format!("{on}.length"),
            1 => format!("{on}.indexOf({}, {})", self.part(), self.spot(0)),
            2 => format!("{on}.lastIndexOf({}, {})", self.part(), self.place()),
            3 => format!("{on}.lastIndexOf({})", self.part()),
            4 => format!("({on}.charCodeAt({}) ?? -1)", self.place()),
            5 => format!("({on}.codePointAt({}) ?? -1)", self.place()),
            6 => {
                let m = ["max", "min"][self.pick(2)];
                let c = self.name("c");
                let more = self.place();
                format!("Math.{m}(...[...{on}].map(({c}) => {c}.charCodeAt() ?? 0), {more})")
            }
            7 => format!("Math.sign({} - {})", self.place(), self.place()),
            8 => format!("{on}.localeCompare({})", self.text(d - 1)),
            9 => self.whole_text(),
            _ => self.place(),
        }
    }

    fn test(&mut self, d: u32) -> String {
        if d == 0 {
            return format!("{} < {}", self.place(), self.place());
        }
        let on = self.text(d - 1);
        match self.pick(6) {
            0 => format!("{on}.includes({}, {})", self.part(), self.place()),
            1 => format!("{on}.startsWith({}, {})", self.part(), self.place()),
            2 => format!("{on}.endsWith({}, {})", self.part(), self.place()),
            3 => {
                let m = ["isInteger", "isFinite", "isNaN", "isSafeInteger"][self.pick(4)];
                format!("Number.{m}({} / {})", self.place(), self.place())
            }
            4 => format!("{on}.concat() < {}", self.part()),
            _ => format!("{on}.concat() === {}", self.part()),
        }
    }
}
