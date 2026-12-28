use std::fmt::Write as _;

struct Gen<'a> {
    bytes: &'a [u8],
    at: usize,
    out: String,
    class: Class,
    made: Vec<String>,
    set: Vec<String>,
}

#[derive(Default)]
struct Class {
    name: String,
    closed: bool,
    walks: bool,
    says: bool,
    fields: Vec<String>,
    gets: Vec<String>,
    sets: Vec<String>,
    methods: Vec<String>,
    statics: Vec<String>,
}

const ASKED: &str = "interface Asked {
  plain(n: i64): i64;
  maybe(n: i64, to: i64): i64 | null;
  each(f: (x: i64, at: i64) => void): void;
}

";

const WAYS: [&str; 6] = ["=", "+=", "-=", "*=", "%= 7 +", "="];

pub fn generate_members(bytes: &[u8]) -> String {
    let mut g = Gen {
        bytes,
        at: 0,
        out: String::new(),
        class: Class::default(),
        made: vec![],
        set: vec![],
    };
    g.out.push_str(ASKED);
    let last = g.pick(3);
    for k in 0..=last {
        g.class(k);
        g.function(k);
        g.made.push(g.class.maker());
    }
    g.through();
    g.out
}

impl Class {
    fn maker(&self) -> String {
        if self.closed {
            format!("{}.make", self.name)
        } else {
            format!("new {}", self.name)
        }
    }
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
            walks: self.pick(2) == 0,
            says: self.pick(2) == 0,
            ..Class::default()
        };
        self.set.clear();
        let says = if self.pick(2) == 0 {
            " implements Asked"
        } else {
            ""
        };
        let _ = writeln!(self.out, "class C{k}{says} {{");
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
            let start = match self.pick(4) {
                0 => format!(": i64 = {}", self.pick(9)),
                1 => format!(" = {}", self.pick(9)),
                2 => match self.class.fields.last() {
                    Some(f) if self.set.contains(f) => format!(" = this.{f} + 1"),
                    _ => " = -3".to_owned(),
                },
                _ => ": i64".to_owned(),
            };
            let _ = writeln!(self.out, "  {name}{start};");
            if start.contains('=') {
                self.set.push(name.clone());
            }
            self.class.fields.push(name);
        }
        self.constructor();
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
        self.asked();
        if self.class.walks {
            self.walk();
        }
        if self.class.says {
            let reads = self.inside();
            let gives = self.number(&reads, 2);
            let _ = write!(
                self.out,
                "\n  toString(): string {{\n    return `<${{{gives}}}>`;\n  }}\n"
            );
        }
        self.out.push_str("}\n\n");
    }

    fn constructor(&mut self) {
        let private = if self.class.closed { "private " } else { "" };
        let fields = self.class.fields.clone();
        let mut params = vec![];
        for p in ["a", "b"] {
            let kept = ["", "", "public ", "readonly "][self.pick(4)];
            params.push(format!("{kept}{p}: i64"));
            match kept {
                "" => {}
                "public " => self.class.fields.push(p.to_owned()),
                _ => self.class.gets.push(p.to_owned()),
            }
        }
        let params = params.join(", ");
        let _ = write!(self.out, "\n  {private}constructor({params}) {{\n");
        if self.pick(3) == 0 {
            self.out.push_str("    a = (a % 1000) + (b % 7);\n");
        }
        for (i, f) in fields.iter().enumerate() {
            let from = if i % 2 == 0 { "a" } else { "b" };
            let _ = writeln!(self.out, "    this.{f} = {from} % {};", 40 + i);
        }
        self.out.push_str("  }\n");
    }

    fn changed(&mut self, name: &str) -> String {
        match self.pick(3) {
            0 => format!("    {name} = ({name} % 1000) * 2;\n"),
            _ => String::new(),
        }
    }

    fn asked(&mut self) {
        let mut reads = self.inside();
        let to = [self.class.fields.clone(), self.class.sets.clone()].concat();
        let block = self.block("this", &to, &reads);
        let gives = self.number(&reads, 2);
        let each = self.number(&reads, 1);
        let _ = write!(
            self.out,
            "\n  each(f: (x: i64, at: i64) => void): void {{\n    f({gives}, 1);\n{block}    \
             f({each}, 2);\n  }}\n"
        );
        let maybe = self.number(&reads, 1);
        let (ret, none) = [(": i64", "-1"), (": i64 | null", "null"), ("", "null")][self.pick(3)];
        let _ = write!(
            self.out,
            "\n  maybe(n: i64){ret} {{\n    if (n % 3 === 0) return {none};\n    return {maybe};\n  }}\n"
        );
        reads.push("n".to_owned());
        let changed = self.changed("n");
        let block = self.block("this", &to, &reads);
        let gives = self.number(&reads, 2);
        let _ = write!(
            self.out,
            "\n  plain(n: i64) {{\n{changed}{block}    return {gives};\n  }}\n"
        );
    }

    fn walk(&mut self) {
        let reads = self.inside();
        let to = [self.class.fields.clone(), self.class.sets.clone()].concat();
        let ty = [": Generator<i64>", ""][self.pick(2)];
        let first = self.number(&reads, 1);
        let _ = write!(
            self.out,
            "\n  *[Symbol.iterator](){ty} {{\n    yield {first};\n"
        );
        for _ in 0..self.pick(3) {
            let block = self.block("this", &to, &reads);
            let (next, test) = (self.number(&reads, 2), self.number(&reads, 1));
            let _ = match self.pick(3) {
                0 => writeln!(self.out, "{block}    yield* [{next}, {test}];"),
                1 => write!(
                    self.out,
                    "{block}    if (({test}) % 3 === 0) return;\n    yield {next};\n"
                ),
                _ => writeln!(self.out, "{block}    yield {next};"),
            };
        }
        self.out.push_str("  }\n");
    }

    fn walked(&mut self, on: &str, to: &[String], reads: &[String]) {
        let line = match self.pick(5) {
            0 => format!("out += `${{[...{on}].join()}} `;"),
            1 => format!("out += `${{Math.max(-9, ...{on})}} `;"),
            2 => format!("out += `${{new Set({on}).size}} `;"),
            3 => format!("out += `${{Array.from({on}, (x) => x % 9).join()}} `;"),
            _ => {
                let block = self.block(on, to, reads);
                let test = self.number(reads, 1);
                format!(
                    "for (const x of {on}) {{\n{block}    if (x % 5 === 0) break;\n    out += `${{x}}:${{{test}}} `;\n  }}"
                )
            }
        };
        let _ = writeln!(self.out, "  {line}");
    }

    fn through(&mut self) {
        self.out.push_str(
            "export function through(i: i64, j: i64): string {\n  const all: Asked[] = [\n",
        );
        for _ in 0..=self.pick(4) {
            if self.pick(3) == 0 {
                self.object();
                continue;
            }
            let class = self.pick(self.made.len());
            let new = self.made[class].clone();
            let _ = writeln!(self.out, "    {new}(i, j),");
        }
        let class = self.pick(self.made.len());
        let test = self.pick(3);
        let _ = write!(
            self.out,
            "  ];
  let out = \"\";
  let sum = 0;
  for (const x of all) {{
    out += `${{x.plain(i % 50)}} ${{x.maybe(j, i) ?? -7}} `;
    x.each((v, at) => {{
      sum += (v % 1000) * at;
    }});
    if (x instanceof C{class}) {{
      out += `C{class} ${{x.plain({test})}} `;
    }}
  }}
  return `${{out}}${{sum}}`;
}}
"
        );
    }

    fn object(&mut self) {
        let reads = ["i % 90".to_owned(), "j % 80".to_owned()];
        let (a, b) = (self.number(&reads, 1), self.number(&reads, 1));
        let plain = if self.pick(2) == 0 {
            format!("plain: (n) => n + {a}")
        } else {
            format!("plain(n) {{ return n - {a}; }}")
        };
        let _ = writeln!(
            self.out,
            "    {{ {plain}, maybe: () => {b}, each(f) {{ f({b}, 3); }} }},"
        );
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
            let changed = self.changed("to");
            let _ = write!(
                self.out,
                "\n  set {name}(to: i64) {{\n{changed}{block}    this.{at} = to % 500;\n  }}\n"
            );
            self.class.sets.push(name.clone());
        }
        self.class.gets.push(name);
    }

    fn method(&mut self, i: usize) {
        let shared = self.pick(3) == 0;
        let held = !shared && self.pick(3) == 0;
        let hidden = if self.pick(4) == 0 { "#" } else { "" };
        let name = format!("{hidden}m{i}");
        let class = self.class.name.clone();
        let (on, first, last) = if shared {
            ("on", format!("static {name}(on: {class}, n: i64): i64"), "")
        } else if held {
            ("this", format!("{name} = (n: i64): i64 =>"), ";")
        } else {
            ("this", format!("{name}(n: i64): i64"), "")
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
        let changed = self.changed("n");
        let block = self.block(on, &to, &reads);
        let gives = self.number(&reads, 2);
        let _ = write!(
            self.out,
            "\n  {first} {{\n{changed}{block}    return {gives};\n  }}{last}\n"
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
        let new = self.class.maker();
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
             const a = {new}(i, j);\n  \
             const b = i % 3 === 0 ? a : {new}(j, 4);\n  let out = \"\";\n"
        );
        for _ in 0..=self.pick(4) {
            let on = if self.pick(2) == 0 { "a" } else { "b" };
            let block = self.block(on, &to, &reads);
            let shown = self.number(&reads, 2);
            let _ = writeln!(self.out, "{block}  out += `${{{shown}}} `;");
            if self.class.walks && self.pick(2) == 0 {
                self.walked(on, &to, &reads);
            }
            if self.class.says && self.pick(2) == 0 {
                let shown = ["`${a} `", "[a, b].join()", "`${i % 2 === 0 ? b : 0}`"][self.pick(3)];
                let _ = writeln!(self.out, "  out += {shown};");
            }
        }
        self.out.push_str("  return out;\n}\n\n");
    }
}
