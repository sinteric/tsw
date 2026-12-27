use std::fmt::Write as _;

use super::CELL;

struct Gen<'a> {
    bytes: &'a [u8],
    at: usize,
    out: String,
    fresh: usize,
    form: Form,
    counted: bool,
    all: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    Text,
    Some,
    Whole,
}

const NAMES: [&str; 5] = ["low", "3", "mid", "high", "12"];
const COUNTS: [&str; 5] = ["30", "1", "-4", "12", "7"];
const TEXTS: [&str; 6] = ["k1", "7", "가나", "a b", "x", "07"];

fn field(name: &str, counted: bool) -> String {
    if counted {
        format!("[{name}]")
    } else if name.starts_with(|c: char| c.is_ascii_digit()) || name.contains(' ') {
        format!("[\"{name}\"]")
    } else {
        format!(".{name}")
    }
}

pub fn generate_records(bytes: &[u8]) -> String {
    let mut g = Gen {
        bytes,
        at: 0,
        out: String::new(),
        fresh: 0,
        form: Form::Text,
        counted: false,
        all: vec![],
    };
    g.counted = g.pick(3) == 0;
    let names = if g.counted {
        COUNTS.map(str::to_owned)
    } else {
        NAMES.map(|n| format!("\"{n}\""))
    };
    let _ = write!(
        g.out,
        "type Name = {};\n\n{CELL}function named(n: i64): Name {{\n  const all: Name[] = [{}];\n  return all[n % 5] ?? {};\n}}\n\n",
        names.join(" | "),
        names.join(", "),
        names[0]
    );
    for k in 0..=g.pick(2) {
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

    fn ty(&self) -> &'static str {
        match self.form {
            Form::Text => "Record<string, i64>",
            Form::Some => "Partial<Record<Name, i64>>",
            Form::Whole => "Record<Name, i64>",
        }
    }

    fn names(&self) -> &'static [&'static str] {
        match self.form {
            Form::Text => &TEXTS,
            _ if self.counted => &COUNTS,
            _ => &NAMES,
        }
    }

    fn by_count(&self) -> bool {
        self.counted && self.form != Form::Text
    }

    fn written(&self, name: &str) -> String {
        match self.by_count() {
            true if name.starts_with('-') => format!("[{name}]"),
            true => name.to_owned(),
            false => format!("\"{name}\""),
        }
    }

    fn literal(&mut self, n: &str) -> String {
        let names = self.names();
        let from = self.pick(names.len());
        let count = match self.form {
            Form::Whole => names.len(),
            _ => self.pick(names.len() + 1),
        };
        let step = 1 + names.len() % 2;
        let all = (0..count).map(|i| {
            let name = names[(from + i * step) % names.len()];
            format!("{}: {n} + {i}", self.written(name))
        });
        let all: Vec<String> = all.collect();
        format!("{{ {} }}", all.join(", "))
    }

    fn function(&mut self, k: usize) {
        self.form = [Form::Text, Form::Some, Form::Whole][self.pick(3)];
        self.all = vec!["r".to_owned()];
        let ty = self.ty();
        for i in 0..self.pick(3) {
            let made = self.literal(&format!("{}", i * 10));
            let name = format!("R{k}x{i}");
            let over = i > 0 && self.pick(2) == 0;
            let made = if over {
                let key = self.written(self.names()[1]);
                format!("{{ ...R{k}x{}, {key}: 99 }}", i - 1)
            } else {
                made
            };
            let _ = write!(self.out, "const {name}: {ty} = {made};\n\n");
            self.all.push(name);
        }
        let made = self.literal("j");
        let _ = write!(
            self.out,
            "export function f{k}(i: i64, j: i64): string {{\n  let out = \"\";\n  const r: {ty} = {made};\n"
        );
        for _ in 0..3 + self.pick(8) {
            self.stmt("i", 1);
        }
        self.out.push_str(
            "  out += ` ${Object.entries(r).map(([k, v]) => `${k}:${v}`).join()}`;\n  return out;\n}\n\n",
        );
    }

    fn key(&mut self, n: &str) -> String {
        let fixed = self.pick(self.names().len());
        match (self.pick(3), self.form) {
            (0, _) if self.by_count() => self.names()[fixed].to_owned(),
            (0, _) => format!("\"{}\"", self.names()[fixed]),
            (1, Form::Text) => format!("`k${{{n} % 7}}`"),
            (_, Form::Text) => format!("`${{{n} * 5 % 23}}`"),
            _ => format!("named({n} + {fixed})"),
        }
    }

    fn place(&mut self, on: &str, n: &str) -> String {
        if self.pick(3) == 0 {
            let at = self.pick(self.names().len());
            return format!("{on}{}", field(self.names()[at], self.by_count()));
        }
        format!("{on}[{}]", self.key(n))
    }

    fn some(&mut self) -> String {
        let at = self.pick(self.all.len());
        self.all[at].clone()
    }

    fn line(&mut self, depth: usize, text: &str) {
        let _ = writeln!(self.out, "{}{text}", "  ".repeat(depth));
    }

    fn stmt(&mut self, n: &str, d: usize) {
        match self.pick(if d < 3 { 12 } else { 8 }) {
            0 | 1 => {
                let to = self.place("r", n);
                self.line(d, &format!("{to} = {n} % 100;"));
            }
            2 => self.bump(n, d),
            3 if self.form != Form::Whole => {
                let at = self.place("r", n);
                self.line(d, &format!("delete {at};"));
            }
            3..=5 => {
                let read = self.read(n);
                self.line(d, &format!("out += `|${{{read}}}`;"));
            }
            6 | 7 => self.made(n, d),
            8 | 9 => {
                let i = self.name("i");
                let times = [3, 9, 25][self.pick(3)];
                self.line(d, &format!("for (let {i} = 0; {i} < {times}; {i}++) {{"));
                for _ in 0..1 + self.pick(2) {
                    self.stmt(&i, d + 1);
                }
                self.line(d, "}");
            }
            _ => {
                let (k, v, on) = (self.name("k"), self.name("v"), self.some());
                self.line(
                    d,
                    &format!("for (const [{k}, {v}] of Object.entries({on})) {{"),
                );
                self.line(d + 1, &format!("out += ` ${{{k}}}=${{{v}}}`;"));
                for _ in 0..self.pick(2) {
                    self.stmt(&v, d + 1);
                }
                self.line(d, "}");
            }
        }
    }

    fn bump(&mut self, n: &str, d: usize) {
        let at = self.place("r", n);
        let line = match (self.form, self.pick(3)) {
            (Form::Whole, 0) => format!("{at}++;"),
            (Form::Whole, _) => format!("{at} += {n} % 9;"),
            (_, 0) => format!("{at} ??= {n} % 50;"),
            (_, _) => format!("{at} = ({at} ?? 5) + 1;"),
        };
        self.line(d, &line);
    }

    fn read(&mut self, n: &str) -> String {
        let on = self.some();
        match self.pick(6) {
            0 if self.form != Form::Whole => {
                format!("Object.hasOwn({on}, {})", self.key(n))
            }
            0 | 1 => format!("Object.keys({on}).join()"),
            2 => format!("Object.values({on}).reduce((a, b) => a * 3 % 1000 + b, 0)"),
            _ if self.form == Form::Whole => self.place(&on, n),
            _ => format!("{} ?? -1", self.place(&on, n)),
        }
    }

    fn made(&mut self, n: &str, d: usize) {
        let (v, on, over) = (self.name("r"), self.some(), self.some());
        let key = self.key(n);
        let made = match self.pick(6) {
            0 => format!("{{ ...{on} }}"),
            5 => format!("{{ ...cell({on}).get() }}"),
            1 => format!("{{ ...{on}, ...{over} }}"),
            2 if self.form != Form::Whole || key.starts_with("named") => {
                format!("{{ ...{on}, [{key}]: {n} % 7, ...{over} }}")
            }
            3 if self.form != Form::Whole && !self.by_count() => {
                let text = "Object.fromEntries(Object.entries(#).map(([k, v]) => [k, v + 1]))";
                text.replace('#', &on)
            }
            _ => format!("{{ ...{on}, [{key}]: {n} % 7 }}"),
        };
        let ty = self.ty();
        self.line(d, &format!("const {v}: {ty} = {made};"));
        let at = self.place(&v, n);
        self.line(d, &format!("{at} = -5;"));
        self.line(
            d,
            &format!("out += ` ${{Object.entries({v}).map(([k, x]) => `${{k}}${{x}}`).join()}}`;"),
        );
        let by = self.name("by");
        self.line(
            d,
            &format!("const {by} = Object.groupBy(Object.keys({v}), (k) => k.slice(0, 1));"),
        );
        self.line(d, &format!("out += ` ${{Object.keys({by}).join()}}`;"));
    }
}
