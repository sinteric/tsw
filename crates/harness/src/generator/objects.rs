use std::fmt::Write as _;

#[derive(Clone, Copy, PartialEq)]
enum Ty {
    Int,
    Text,
    Flag,
    Float,
    MaybeText,
    MaybeInt,
    Three,
    Two,
    Ints,
    ReadInts,
    Pair,
    One,
}

const NAMES: [&str; 9] = ["a", "b", "c", "d", "e", "f", "g", "h", "k"];

#[derive(Clone, PartialEq)]
struct Field {
    name: &'static str,
    ty: Ty,
    kept: bool,
}

#[derive(Clone)]
struct Record {
    shown: String,
    fields: Vec<Field>,
    class: bool,
}

struct Union {
    name: String,
    part: Option<String>,
    tag: &'static str,
    kinds: Vec<&'static str>,
    cases: Vec<Record>,
}

#[derive(Clone)]
struct Var {
    name: String,
    of: Record,
}

struct Gen<'b> {
    bytes: &'b [u8],
    at: usize,
    out: String,
    records: Vec<Record>,
    unions: Vec<Union>,
    vars: Vec<Var>,
    fresh: usize,
}

pub fn generate_objects(bytes: &[u8]) -> String {
    let mut g = Gen {
        bytes,
        at: 0,
        out: String::new(),
        records: vec![],
        unions: vec![],
        vars: vec![],
        fresh: 0,
    };
    g.program();
    g.out
}

impl Ty {
    fn shown(self) -> &'static str {
        match self {
            Ty::Int => "i64",
            Ty::Text => "string",
            Ty::Flag => "boolean",
            Ty::Float => "f64",
            Ty::MaybeText => "string | null",
            Ty::MaybeInt => "i64 | null",
            Ty::Three => "\"x\" | \"y\" | \"z\"",
            Ty::Two => "\"y\" | \"x\"",
            Ty::Ints => "i64[]",
            Ty::ReadInts => "readonly i64[]",
            Ty::Pair => "{ b: string; a: i64 }",
            Ty::One => "{ a: i64 }",
        }
    }

    fn of(name: &str) -> &'static [Ty] {
        match name {
            "a" => &[Ty::Int],
            "b" => &[Ty::Text],
            "c" => &[Ty::Flag],
            "d" => &[Ty::Float],
            "e" => &[Ty::MaybeText, Ty::Text],
            "f" => &[Ty::Three, Ty::Two, Ty::Text],
            "g" => &[Ty::Ints, Ty::ReadInts],
            "h" => &[Ty::Pair, Ty::One],
            _ => &[Ty::MaybeInt],
        }
    }

    fn read_as(self, to: Ty) -> bool {
        self == to
            || matches!(
                (self, to),
                (Ty::Text, Ty::MaybeText)
                    | (Ty::Two, Ty::Three)
                    | (Ty::Ints, Ty::ReadInts)
                    | (Ty::Pair, Ty::One)
            )
    }

    fn plain(self) -> bool {
        matches!(self, Ty::Int | Ty::Text | Ty::Flag | Ty::Float)
    }
}

impl Record {
    fn field(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|f| f.name == name)
    }

    fn fits(&self, to: &Record) -> bool {
        to.fields.iter().all(|t| {
            self.field(t.name).is_some_and(|f| {
                if t.kept {
                    f.ty.read_as(t.ty)
                } else {
                    !f.kept && f.ty == t.ty
                }
            })
        })
    }

    fn copies(&self) -> bool {
        !self.class && self.fields.iter().all(|f| !f.kept)
    }
}

fn read(x: &str, f: &Field) -> String {
    let at = format!("{x}.{}", f.name);
    match f.ty {
        Ty::MaybeText => format!("${{{at} ?? \"-\"}}"),
        Ty::MaybeInt => format!("${{{at} ?? -1}}"),
        Ty::Ints | Ty::ReadInts => format!("${{{at}.length}}:${{{at}[0] ?? 0}}"),
        Ty::Pair => format!("${{{at}.a}}${{{at}.b}}"),
        Ty::One => format!("${{{at}.a}}"),
        _ => format!("${{{at}}}"),
    }
}

fn change(x: &str, f: &Field) -> Option<String> {
    let at = format!("{x}.{}", f.name);
    match f.ty {
        Ty::Ints => return Some(format!("{at}.push(7);")),
        Ty::Pair | Ty::One => return Some(format!("{at}.a += 1;")),
        _ if f.kept => return None,
        _ => {}
    }
    Some(match f.ty {
        Ty::Int => format!("{at} += 1;"),
        Ty::Text => format!("{at} = \"w\";"),
        Ty::Flag => format!("{at} = !{at};"),
        Ty::Float => format!("{at} = {at} * 2;"),
        Ty::MaybeText => format!("{at} = {at} === null ? \"v\" : null;"),
        Ty::MaybeInt => format!("{at} = {at} === null ? 5 : null;"),
        Ty::Three => format!("{at} = \"z\";"),
        Ty::Two => format!("{at} = {at} === \"y\" ? \"x\" : \"y\";"),
        _ => format!("{at} = [4, 5];"),
    })
}

fn type_of(fields: &[Field], tag: Option<(&str, &str)>, at: usize) -> String {
    let mut all: Vec<String> = fields
        .iter()
        .map(|f| {
            let kept = if f.kept { "readonly " } else { "" };
            format!("{kept}{}: {}", f.name, f.ty.shown())
        })
        .collect();
    if let Some((tag, kind)) = tag {
        all.insert(at.min(all.len()), format!("{tag}: {kind}"));
    }
    format!("{{ {} }}", all.join("; "))
}

impl Gen<'_> {
    fn pick(&mut self, n: usize) -> usize {
        let b = self.bytes.get(self.at).copied().unwrap_or(0);
        self.at += 1;
        usize::from(b) % n.max(1)
    }

    fn chance(&mut self, percent: usize) -> bool {
        self.pick(100) < percent
    }

    fn name(&mut self, prefix: &str) -> String {
        self.fresh += 1;
        format!("{prefix}{}", self.fresh)
    }

    fn line(&mut self, s: &str) {
        self.out.push_str(s);
        self.out.push('\n');
    }

    fn program(&mut self) {
        for i in 0..3 + self.pick(4) {
            self.record(i);
        }
        for i in 0..1 + self.pick(3) {
            self.union(i);
        }
        self.class();
        self.line("export function run(n: i64): string {");
        self.line("const out: string[] = [];");
        for _ in 0..6 + self.pick(14) {
            self.stmt();
        }
        for v in std::mem::take(&mut self.vars) {
            let shown: String = v.of.fields.iter().map(|f| read(&v.name, f)).collect();
            self.line(&format!("out.push(`{shown}`);"));
        }
        self.line("return out.join(\"|\");\n}");
    }

    fn fields(&mut self, least: usize) -> Vec<Field> {
        let mut names = NAMES.to_vec();
        let count = least + self.pick(names.len() - least);
        let mut out = vec![];
        for _ in 0..count {
            let at = self.pick(names.len());
            let name = names.swap_remove(at);
            let all = Ty::of(name);
            let other = self.chance(30);
            let ty = if other {
                all[self.pick(all.len())]
            } else {
                all[0]
            };
            let kept = self.chance(25);
            out.push(Field { name, ty, kept });
        }
        out
    }

    fn record(&mut self, i: usize) {
        let fields = self.fields(1);
        let written = type_of(&fields, None, 0);
        let shown = match self.pick(3) {
            0 => written,
            1 => {
                self.line(&format!("type R{i} = {written};"));
                format!("R{i}")
            }
            _ => {
                let base = &fields[..fields.len() / 2];
                let own = &fields[fields.len() / 2..];
                let base = type_of(base, None, 0);
                let own = type_of(own, None, 0);
                self.line(&format!("interface B{i} {base}"));
                self.line(&format!("interface R{i} extends B{i} {own}"));
                format!("R{i}")
            }
        };
        let of = Record {
            shown,
            fields,
            class: false,
        };
        self.show_and_poke(i, &of);
        self.records.push(of);
    }

    fn show_and_poke(&mut self, i: usize, of: &Record) {
        let t = &of.shown;
        let shown: String = of.fields.iter().map(|f| read("x", f)).collect();
        self.line(&format!(
            "function show{i}(x: {t}): string {{ return `{shown}`; }}"
        ));
        let changes: Vec<String> = of.fields.iter().filter_map(|f| change("x", f)).collect();
        self.line(&format!(
            "function poke{i}(x: {t}): void {{ {} }}",
            changes.join(" ")
        ));
    }

    fn union(&mut self, i: usize) {
        let flag = self.chance(40);
        let (tag, kinds): (_, Vec<&'static str>) = if flag {
            ("ok", vec!["true", "false"])
        } else {
            let all = vec!["\"p\"", "\"q\"", "\"r\"", "\"p s\""];
            let count = 2 + self.pick(3);
            ("t", all.into_iter().take(count).collect())
        };
        let named = self.chance(60);
        let mut cases = vec![];
        for (k, kind) in kinds.iter().enumerate() {
            let fields = self.fields(0);
            let at = self.pick(3);
            let written = type_of(&fields, Some((tag, kind)), at);
            let shown = if named {
                self.line(&format!("type U{i}{k} = {written};"));
                format!("U{i}{k}")
            } else {
                written
            };
            cases.push(Record {
                shown,
                fields,
                class: false,
            });
        }
        let all: Vec<&str> = cases.iter().map(|c| c.shown.as_str()).collect();
        let name = format!("U{i}");
        let lines = format!("type U{i} = {};", all.join(" | "));
        let part = (named && kinds.len() > 2).then(|| format!("V{i}"));
        let less = format!("type V{i} = {};", all[1..].join(" | "));
        self.line(&lines);
        if part.is_some() {
            self.line(&less);
        }
        let u = Union {
            name,
            part,
            tag,
            kinds,
            cases,
        };
        self.reader(i, &u);
        self.unions.push(u);
    }

    fn reader(&mut self, i: usize, u: &Union) {
        self.line(&format!("function case{i}(u: {}): string {{", u.name));
        let by_switch = self.chance(50);
        if by_switch {
            self.line(&format!("switch (u.{}) {{", u.tag));
        }
        let last = u.kinds.len() - 1;
        for (k, (kind, of)) in u.kinds.iter().zip(&u.cases).enumerate() {
            let shown: String = of.fields.iter().map(|f| read("u", f)).collect();
            let change = of.fields.first().and_then(|f| change("u", f));
            let body = format!(
                "{} return `{}${{u.{}}}{shown}`;",
                change.unwrap_or_default(),
                k,
                u.tag
            );
            if by_switch {
                self.line(&format!("case {kind}: {body}"));
            } else if k == last {
                self.line(&body);
            } else if u.tag == "ok" && self.chance(50) {
                self.line(&format!("if (u.ok) {{ {body} }}"));
            } else {
                self.line(&format!("if (u.{} === {kind}) {{ {body} }}", u.tag));
            }
        }
        self.line(if by_switch { "}\n}" } else { "}" });
    }

    fn class(&mut self) {
        let mut names = NAMES.to_vec();
        let mut fields = vec![];
        while !names.is_empty() {
            let at = self.pick(names.len());
            let name = names.swap_remove(at);
            let ty = Ty::of(name)[0];
            let kept = self.chance(10);
            fields.push(Field { name, ty, kept });
        }
        self.line("class K {");
        for f in &fields {
            let value = self.value(f.ty, "4");
            let kept = if f.kept { "readonly " } else { "" };
            self.line(&format!("{kept}{}: {} = {value};", f.name, f.ty.shown()));
        }
        self.line("}");
        self.records.push(Record {
            shown: "K".to_owned(),
            fields,
            class: true,
        });
    }

    fn value(&mut self, t: Ty, n: &str) -> String {
        let k = self.pick(9);
        match t {
            Ty::Int => format!("{n} + {k}"),
            Ty::MaybeInt | Ty::MaybeText if k < 4 => "null".to_owned(),
            Ty::MaybeInt => format!("{n} * {k}"),
            Ty::Text | Ty::MaybeText => format!("\"s{k}\""),
            Ty::Flag => format!("{n} > {k}"),
            Ty::Float => format!("{k}.5"),
            Ty::Three => ["\"x\"", "\"y\"", "\"z\""][k % 3].to_owned(),
            Ty::Two => ["\"x\"", "\"y\""][k % 2].to_owned(),
            Ty::Ints | Ty::ReadInts => format!("[{n}, {k}]"),
            Ty::Pair => format!("{{ a: {n}, b: \"h{k}\" }}"),
            Ty::One => format!("{{ a: {n} }}"),
        }
    }

    fn literal(&mut self, of: &Record, tag: Option<(&str, &str)>) -> String {
        let mut parts = vec![];
        for f in &of.fields {
            let value = self.value(f.ty, "n");
            let at = self.pick(parts.len() + 1);
            parts.insert(at, format!("{}: {value}", f.name));
        }
        if let Some((tag, kind)) = tag {
            let at = self.pick(parts.len() + 1);
            parts.insert(at, format!("{tag}: {kind}"));
        }
        format!("{{ {} }}", parts.join(", "))
    }

    fn declare(&mut self, value: &str, of: &Record, typed: bool) {
        let name = self.name("v");
        let ty = if typed {
            format!(": {}", of.shown)
        } else {
            String::new()
        };
        self.line(&format!("const {name}{ty} = {value};"));
        self.vars.push(Var {
            name,
            of: of.clone(),
        });
    }

    fn some_record(&mut self) -> (usize, Record) {
        let i = self.pick(self.records.len() - 1);
        (i, self.records[i].clone())
    }

    fn fitting(&mut self, to: &Record) -> Option<String> {
        let all = self.vars.iter().filter(|v| v.of.fits(to));
        let all: Vec<String> = all.map(|v| v.name.clone()).collect();
        (!all.is_empty()).then(|| all[self.pick(all.len())].clone())
    }

    fn made(&mut self, to: &Record) -> String {
        match self.fitting(to) {
            Some(v) if self.chance(80) => v,
            _ => self.literal(to, None),
        }
    }

    fn some_var(&mut self) -> Option<Var> {
        let k = self.pick(self.vars.len());
        self.vars.get(k).cloned()
    }

    fn stmt(&mut self) {
        let (i, r) = self.some_record();
        match self.pick(12) {
            0 => {
                let value = self.literal(&r, None);
                self.declare(&value, &r, true);
            }
            1 => {
                let k = self.records.last().expect("the class is last").clone();
                self.declare("new K()", &k, false);
            }
            2 => {
                let value = self.made(&r);
                self.line(&format!("out.push(show{i}({value}));"));
            }
            3 => {
                if let Some(v) = self.fitting(&r) {
                    self.line(&format!("poke{i}({v});"));
                }
            }
            4 => {
                let value = self.made(&r);
                self.declare(&value, &r, true);
            }
            5 => {
                let (a, b) = (self.made(&r), self.made(&r));
                let k = self.pick(9);
                self.declare(&format!("n > {k} ? {a} : {b}"), &r, true);
            }
            6 => self.list(i, &r),
            7 => {
                let value = self.made(&r);
                let (k, m) = (self.pick(9), self.name("m"));
                let t = &r.shown;
                self.line(&format!(
                    "const {m}: {t} | null = n > {k} ? {value} : null;\nif ({m} !== null) {{ poke{i}({m}); out.push(show{i}({m})); }}"
                ));
            }
            8 => self.spread(&r),
            9 => self.wider(),
            10 => self.rest(),
            _ => self.tagged(),
        }
    }

    fn list(&mut self, i: usize, r: &Record) {
        let items: Vec<String> = (0..self.pick(4)).map(|_| self.made(r)).collect();
        let xs = self.name("xs");
        let t = &r.shown;
        let line = format!("const {xs}: ({t})[] = [{}];", items.join(", "));
        self.line(&line);
        if self.chance(50) {
            self.line(&format!("for (const x of {xs}) poke{i}(x);"));
        }
        let fits = |(_, to): &(usize, &Record)| r.fits(to) && !to.class;
        let shows: Vec<usize> = self
            .records
            .iter()
            .enumerate()
            .filter(fits)
            .map(|(k, _)| k)
            .collect();
        for k in shows {
            self.line(&format!("out.push({xs}.map((x) => show{k}(x)).join());"));
        }
    }

    fn spread(&mut self, r: &Record) {
        let Some(from) = self.some_var() else {
            return;
        };
        let mut parts = vec![format!("...{}", from.name)];
        for f in &r.fields {
            let given = from.of.field(f.name).is_some_and(|g| g.ty.read_as(f.ty));
            if !given || self.chance(20) {
                let value = self.value(f.ty, "n");
                parts.push(format!("{}: {value}", f.name));
            }
        }
        self.declare(&format!("{{ {} }}", parts.join(", ")), r, true);
    }

    fn wider(&mut self) {
        let Some(from) = self.some_var().filter(|v| v.of.copies()) else {
            return;
        };
        let mut fields = from.of.fields.clone();
        let mut parts = vec![format!("...{}", from.name)];
        for name in ["a", "b", "c", "d"] {
            if !self.chance(30) {
                continue;
            }
            let ty = Ty::of(name)[0];
            let value = self.value(ty, "n");
            parts.push(format!("{name}: {value}"));
            if from.of.field(name).is_none() {
                fields.push(Field {
                    name,
                    ty,
                    kept: false,
                });
            }
        }
        let of = Record {
            shown: String::new(),
            fields,
            class: false,
        };
        self.declare(&format!("{{ {} }}", parts.join(", ")), &of, false);
    }

    fn rest(&mut self) {
        let Some(from) = self.some_var().filter(|v| v.of.copies()) else {
            return;
        };
        let mut fields = from.of.fields.clone();
        if fields.is_empty() {
            return;
        }
        let one = fields.remove(self.pick(fields.len()));
        let (x, r) = (self.name("o"), self.name("v"));
        let line = format!("const {{ {}: {x}, ...{r} }} = {};", one.name, from.name);
        self.line(&line);
        if one.ty.plain() {
            self.line(&format!("out.push(`${{{x}}}`);"));
        }
        self.vars.push(Var {
            name: r,
            of: Record {
                shown: String::new(),
                fields,
                class: false,
            },
        });
    }

    fn tagged(&mut self) {
        let i = self.pick(self.unions.len());
        let from = usize::from(self.unions[i].part.is_some() && self.chance(50));
        let count = self.unions[i].kinds.len() - from;
        let mut values = vec![];
        for _ in 0..2 {
            let k = from + self.pick(count);
            let (tag, kind) = (self.unions[i].tag, self.unions[i].kinds[k]);
            let of = self.unions[i].cases[k].clone();
            values.push(self.literal(&of, Some((tag, kind))));
        }
        let u = self.name("u");
        let t = match &self.unions[i].part {
            Some(v) if from == 1 => v.clone(),
            _ => self.unions[i].name.clone(),
        };
        let k = self.pick(9);
        let (a, b) = (&values[0], &values[1]);
        self.line(&format!("const {u}: {t} = n > {k} ? {a} : {b};"));
        let cases = &self.unions[i].cases[from..];
        let mut lines = String::new();
        for (k, r) in self.records.iter().enumerate().filter(|(_, r)| !r.class) {
            if cases.iter().all(|c| c.fits(r)) {
                let _ = writeln!(lines, "poke{k}({u}); out.push(show{k}({u}));");
            }
        }
        self.out.push_str(&lines);
        self.line(&format!("out.push(case{i}({u}));"));
    }
}
