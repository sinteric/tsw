use std::fmt::Write as _;

struct Gen<'a> {
    bytes: &'a [u8],
    at: usize,
    out: String,
    class: Class,
}

#[derive(Default)]
struct Class {
    name: String,
    closed: bool,
    fields: Vec<String>,
    gets: Vec<String>,
    sets: Vec<String>,
    methods: Vec<String>,
    statics: Vec<String>,
}

const WAYS: [&str; 6] = ["=", "+=", "-=", "*=", "%= 7 +", "="];

pub fn generate_members(bytes: &[u8]) -> String {
    let mut g = Gen {
        bytes,
        at: 0,
        out: String::new(),
        class: Class::default(),
    };
    for k in 0..=g.pick(2) {
        g.class(k);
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

    fn one_of(&mut self, all: &[String]) -> Option<String> {
        let i = self.pick(all.len());
        all.get(i).cloned()
    }

    fn number(&mut self, reads: &[String], depth: usize) -> String {
        if depth == 0 || self.pick(4) == 0 {
            return if self.pick(3) == 0 {
                self.pick(50).to_string()
            } else {
                self.one_of(reads).unwrap_or_else(|| "1".to_owned())
            };
        }
        let (a, b) = (self.number(reads, depth - 1), self.number(reads, depth - 1));
        match self.pick(5) {
            0 => format!("(({a}) % 1000 + ({b}) % 1000)"),
            1 => format!("(({a}) % 1000 - ({b}) % 1000)"),
            2 => format!("(({a}) % 100 * (({b}) % 100))"),
            3 => format!("(({a}) < ({b}) ? ({a}) : ({b}))"),
            _ => format!("Math.max({a}, {b})"),
        }
    }

    fn inside(&self) -> Vec<String> {
        let c = &self.class;
        let own = c.fields.iter().chain(&c.gets).map(|f| format!("this.{f}"));
        let shared = c.statics.iter().map(|s| format!("{}.{s}", c.name));
        own.chain(shared).collect()
    }

    fn change(&mut self, on: &str, to: &[String], reads: &[String]) -> Option<String> {
        let at = self.one_of(to)?;
        if self.pick(5) == 0 {
            return Some(format!("{on}.{at}++;"));
        }
        let way = WAYS[self.pick(WAYS.len())];
        let by = self.number(reads, 1);
        Some(format!("{on}.{at} {way} ({by}) % 100;"))
    }

    fn block(&mut self, on: &str, to: &[String], reads: &[String]) -> String {
        let mut out = String::new();
        for _ in 0..self.pick(3) {
            let Some(change) = self.change(on, to, reads) else {
                break;
            };
            if self.pick(3) == 0 {
                let test = self.number(reads, 1);
                let _ = writeln!(out, "    if (({test}) % 2 === 0) {{ {change} }}");
            } else {
                let _ = writeln!(out, "    {change}");
            }
        }
        out
    }

    fn class(&mut self, k: usize) {
        self.class = Class {
            name: format!("C{k}"),
            closed: self.pick(3) == 0,
            ..Class::default()
        };
        let _ = writeln!(self.out, "class C{k} {{");
        for i in 0..self.pick(3) {
            let hidden = if self.pick(2) == 0 { "#" } else { "" };
            let reads = self.class.statics.clone();
            let reads: Vec<String> = reads.iter().map(|s| format!("C{k}.{s}")).collect();
            let value = if self.pick(2) == 0 || reads.is_empty() {
                format!("{}", self.pick(200))
            } else {
                format!("{} * 2", reads[self.pick(reads.len())])
            };
            let name = format!("{hidden}S{i}");
            let _ = writeln!(self.out, "  static readonly {name}: i64 = {value};");
            self.class.statics.push(name);
        }
        for i in 0..=self.pick(3) {
            let hidden = if self.pick(2) == 0 { "#" } else { "" };
            let name = format!("{hidden}f{i}");
            let start = match self.pick(3) {
                0 => format!(" = {}", self.pick(9)),
                _ => String::new(),
            };
            let _ = writeln!(self.out, "  {name}: i64{start};");
            self.class.fields.push(name);
        }
        let private = if self.class.closed { "private " } else { "" };
        let _ = write!(self.out, "\n  {private}constructor(a: i64, b: i64) {{\n");
        for (i, f) in self.class.fields.clone().iter().enumerate() {
            let from = if i % 2 == 0 { "a" } else { "b" };
            let _ = writeln!(self.out, "    this.{f} = {from} % {};", 40 + i);
        }
        self.out.push_str("  }\n");
        if self.class.closed {
            let _ = write!(
                self.out,
                "\n  static make(a: i64, b: i64): C{k} {{\n    return new C{k}(a, b);\n  }}\n"
            );
        }
        for i in 0..self.pick(3) {
            self.accessors(i);
        }
        for i in 0..=self.pick(2) {
            self.method(i);
        }
        self.out.push_str("}\n\n");
    }

    fn accessors(&mut self, i: usize) {
        let hidden = if self.pick(4) == 0 { "#" } else { "" };
        let name = format!("{hidden}g{i}");
        let reads = self.inside();
        let fields = self.class.fields.clone();
        let block = self.block("this", &fields, &reads);
        let gives = self.number(&reads, 2);
        let written = if self.pick(2) == 0 { ": i64" } else { "" };
        let _ = write!(
            self.out,
            "\n  get {name}(){written} {{\n{block}    return {gives};\n  }}\n"
        );
        if self.pick(3) > 0 {
            let mut reads = reads;
            reads.push("to".to_owned());
            let block = self.block("this", &fields, &reads);
            let at = self.one_of(&fields).unwrap_or_default();
            let _ = write!(
                self.out,
                "\n  set {name}(to: i64) {{\n{block}    this.{at} = to % 500;\n  }}\n"
            );
            self.class.sets.push(name.clone());
        }
        self.class.gets.push(name);
    }

    fn method(&mut self, i: usize) {
        let shared = self.pick(3) == 0;
        let hidden = if self.pick(4) == 0 { "#" } else { "" };
        let name = format!("{hidden}m{i}");
        let class = self.class.name.clone();
        let (on, first) = if shared {
            ("on", format!("static {name}(on: {class}, n: i64)"))
        } else {
            ("this", format!("{name}(n: i64)"))
        };
        let mut reads: Vec<String> = self.inside();
        for r in &mut reads {
            if let Some(rest) = r.strip_prefix("this.") {
                *r = format!("{on}.{rest}");
            }
        }
        reads.push("n".to_owned());
        for m in self.class.methods.clone() {
            reads.push(m.replace('@', on));
        }
        let to = [self.class.fields.clone(), self.class.sets.clone()].concat();
        let block = self.block(on, &to, &reads);
        let gives = self.number(&reads, 2);
        let _ = write!(
            self.out,
            "\n  {first}: i64 {{\n{block}    return {gives};\n  }}\n"
        );
        self.class.methods.push(if shared {
            format!("{class}.{name}(@, 3)")
        } else {
            format!("@.{name}(5)")
        });
    }

    fn function(&mut self, k: usize) {
        let open = |all: &[String]| -> Vec<String> {
            let seen = all.iter().filter(|n| !n.contains('#'));
            seen.cloned().collect()
        };
        let made = if self.class.closed { ".make" } else { "" };
        let new = if self.class.closed { "" } else { "new " };
        let fields = open(&self.class.fields);
        let to = [fields.clone(), open(&self.class.sets)].concat();
        let mut reads = vec!["i".to_owned(), "j".to_owned()];
        for n in fields.iter().chain(&open(&self.class.gets)) {
            reads.push(format!("a.{n}"));
            reads.push(format!("b.{n}"));
        }
        for m in open(&self.class.methods) {
            reads.push(m.replace('@', "a"));
            reads.push(m.replace('@', "b"));
        }
        for s in open(&self.class.statics) {
            reads.push(format!("C{k}.{s}"));
        }
        let _ = write!(
            self.out,
            "export function f{k}(i: i64, j: i64): string {{\n  \
             const a = {new}C{k}{made}(i, j);\n  \
             const b = i % 3 === 0 ? a : {new}C{k}{made}(j, 4);\n  let out = \"\";\n"
        );
        for _ in 0..=self.pick(4) {
            let on = if self.pick(2) == 0 { "a" } else { "b" };
            let block = self.block(on, &to, &reads);
            let shown = self.number(&reads, 2);
            let _ = writeln!(self.out, "{block}  out += `${{{shown}}} `;");
        }
        self.out.push_str("  return out;\n}\n\n");
    }
}
