use std::fmt::Write as _;

struct Gen<'a> {
    bytes: &'a [u8],
    at: usize,
}

struct Pattern {
    text: String,
    groups: usize,
    whole: bool,
    named: bool,
    refers: bool,
    narrow: bool,
    repeats: usize,
}

const ALPHABETS: [&[&str]; 7] = [
    &["a", "b"],
    &["a", "b", "c", "A", "B", "1", "_", " ", "-"],
    &["a", "é", "가", "한", "😀", "b"],
    &["a", "b", "\\n", "\\r", " ", "1"],
    &["s", "S", "ſ", "ß", "K", "k", "\u{212a}"],
    &["σ", "ς", "Σ", " ", "a", "B"],
    &["a", "1", "b", "2", " ", "c", "_"],
];

const ATOMS: [&str; 32] = [
    "a", "b", "c", "A", "B", "1", "2", "_", " ", "-", "é", "가", "한", "K", "s", "S", "ß", ".",
    ".", "\\d", "\\D", "\\w", "\\W", "\\s", "\\S", "\\n", "\\x61", "\\u0062", "\\.", "[^]", "Σ",
    "ς",
];

const NARROW_ATOMS: [&str; 5] = ["a", "b", "ab", "[ab]", "."];

const WHOLE_ATOMS: [&str; 6] = [
    "😀",
    "\\p{L}",
    "\\p{Lu}",
    "\\P{L}",
    "\\p{Script=Hangul}",
    "\\u{1F600}",
];

const IN_CLASS: [&str; 22] = [
    "a", "b", "c", "A", "0", "_", "é", "가", "힣", "\\d", "\\w", "\\s", "\\D", "\\W", "\\n", "k",
    "s", "Σ", "a-c", "A-Z", "0-9", "가-힣",
];

const REPEATS: [&str; 6] = ["?", "{2}", "{1,2}", "{0,1}", "{0}", "{1,3}"];

const HEAD: &str = r#"function part(x: string | null): string {
  return x === null ? "~" : `<${x}>`;
}

function one(m: RegExpExecArray | null): string {
  return m === null ? "-" : `${m.index}:${m.map(part).join("")}`;
}

function first(p: RegExp, t: string): string {
  const m = p.exec(t);
  return `${p.test(t)} ${m?.[0] ?? "-"} ${one(m)}`;
}

function every(p: RegExp, t: string): string {
  return [...t.matchAll(p)].map((m) => one(m)).join("/");
}

function read(text: string, flags: string): RegExp {
  const r = parseRegExp(text, flags);
  if (!r.ok) throw new Error(r.error);
  return r.pattern;
}

"#;

pub fn generate_patterns(bytes: &[u8]) -> String {
    let mut g = Gen { bytes, at: 0 };
    let mut out = HEAD.to_owned();
    for (name, whole) in [("TEXTS", true), ("PLAIN", false)] {
        let texts: Vec<String> = (0..12).map(|_| g.text(whole)).collect();
        let _ = writeln!(
            out,
            "const {name}: readonly string[] = [{}];",
            texts.join(", ")
        );
    }
    for i in 0..=g.pick(3) {
        g.function(i, &mut out);
    }
    out
}

impl Gen<'_> {
    fn pick(&mut self, n: usize) -> usize {
        let b = self.bytes.get(self.at).copied().unwrap_or(0);
        self.at += 1;
        usize::from(b) % n.max(1)
    }

    fn one<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.pick(of.len())]
    }

    fn text(&mut self, whole: bool) -> String {
        let from = self.one(&ALPHABETS);
        let parts = (0..self.pick(9)).map(|_| match self.one(from) {
            "😀" if !whole => "q",
            c => c,
        });
        format!("\"{}\"", parts.collect::<String>())
    }

    fn function(&mut self, i: usize, out: &mut String) {
        let whole = self.pick(2) == 0;
        let any_case = self.pick(4) == 0;
        let mut p = Pattern {
            text: String::new(),
            groups: 0,
            whole,
            named: self.pick(4) == 0,
            refers: !any_case && self.pick(2) == 0,
            narrow: self.pick(3) == 0,
            repeats: 0,
        };
        self.either(&mut p, 0);
        if p.text.is_empty() {
            p.text.push_str("(?:)");
        }
        let mut flags = String::new();
        flags.extend(any_case.then_some('i'));
        flags.extend((self.pick(4) == 0).then_some('m'));
        flags.extend((self.pick(4) == 0).then_some('s'));
        flags.extend(whole.then_some('u'));
        let mut every = format!("g{flags}");
        every.extend((self.pick(3) == 0).then_some('y'));
        let texts = if whole { "TEXTS" } else { "PLAIN" };
        let _ = writeln!(out, "export function patterns{i}(): string {{");
        let _ = writeln!(out, "  const out: string[] = [];");
        let from_text = self.pick(3) == 0;
        let (one, all) = if from_text {
            let text = p.text.replace('\\', "\\\\");
            let _ = writeln!(out, "  const once = read(\"{text}\", \"{flags}\");");
            let _ = writeln!(out, "  const each = read(\"{text}\", \"{every}\");");
            ("once".to_owned(), "each".to_owned())
        } else {
            (
                format!("/{}/{flags}", p.text),
                format!("/{}/{every}", p.text),
            )
        };
        let _ = writeln!(out, "  for (const t of {texts}) {{");
        let mut line = |code: &str| {
            let _ = writeln!(out, "    out.push({code});");
        };
        line(&format!("`${{{one}.test(t)}} ${{t.search({one})}}`"));
        line(&format!("one({one}.exec(t))"));
        if !from_text {
            line(&format!("one(t.match({one}))"));
            line(&format!("(t.match({all}) ?? []).join(\"+\")"));
        }
        line(&format!(
            "[...t.matchAll({all})].map((m) => one(m)).join(\"/\")"
        ));
        line(&format!(
            "t.replace({all}, \"[$]\"), t.replace({one}, \"\")"
        ));
        line(&format!(
            "t.replaceAll({all}, (x) => `(${{x}})`), first({one}, t), every({all}, t)"
        ));
        if p.groups == 0 {
            line(&format!("t.split({one}).join(\"%\")"));
        }
        if p.named {
            line(&format!("{one}.exec(t)?.groups?.n1 ?? \"none\""));
        }
        out.push_str("  }\n  return out.join(\"\\n\");\n}\n");
    }

    fn either(&mut self, p: &mut Pattern, depth: usize) {
        let count = [1, 1, 1, 2, 3][self.pick(5)];
        for i in 0..count {
            if i > 0 {
                p.text.push('|');
            }
            let terms = if depth < 4 {
                [0, 1, 1, 2, 2, 3, 4][self.pick(7)]
            } else {
                1
            };
            for _ in 0..terms {
                self.term(p, depth);
            }
        }
    }

    fn term(&mut self, p: &mut Pattern, depth: usize) {
        match self.pick(20) {
            0 | 1 => p.text.push_str(self.one(&["^", "$", "\\b", "\\B"])),
            2 if depth < 4 => {
                p.text.push_str(self.one(&["(?=", "(?!", "(?<=", "(?<!"]));
                self.either(p, depth + 1);
                p.text.push(')');
            }
            3 if p.refers && p.groups > 0 => {
                let group = 1 + self.pick(p.groups);
                let _ = write!(p.text, "(?:\\{group})");
            }
            _ => self.repeated(p, depth),
        }
    }

    fn repeated(&mut self, p: &mut Pattern, depth: usize) {
        let repeat = match self.pick(9) {
            0..5 => "",
            5 | 6 if p.repeats == 0 => self.one(&["*", "+", "{2,}"]),
            _ => self.one(&REPEATS),
        };
        let open = repeat.starts_with(['*', '+']) || repeat.ends_with(",}");
        p.repeats += usize::from(open);
        self.atom(p, depth);
        p.repeats -= usize::from(open);
        p.text.push_str(repeat);
        if !repeat.is_empty() && self.pick(3) == 0 {
            p.text.push('?');
        }
    }

    fn atom(&mut self, p: &mut Pattern, depth: usize) {
        match self.pick(12) {
            0 | 1 if depth < 4 => {
                p.groups += 1;
                let group = p.groups;
                p.text.push('(');
                if p.named {
                    let _ = write!(p.text, "?<n{group}>");
                }
                self.either(p, depth + 1);
                p.text.push(')');
            }
            2 | 3 if depth < 4 => {
                p.text.push_str("(?:");
                self.either(p, depth + 1);
                p.text.push(')');
            }
            _ if p.narrow => p.text.push_str(self.one(&NARROW_ATOMS)),
            4 | 5 => {
                p.text.push_str(self.one(&["[", "[", "[^"]));
                for _ in 0..=self.pick(3) {
                    p.text.push_str(self.one(&IN_CLASS));
                }
                p.text.push(']');
            }
            6 if p.whole => p.text.push_str(self.one(&WHOLE_ATOMS)),
            _ => p.text.push_str(self.one(&ATOMS)),
        }
    }
}
