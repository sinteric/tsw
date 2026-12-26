use std::fmt::Write as _;

use super::CELL;

struct Gen<'a> {
    bytes: &'a [u8],
    at: usize,
    named: Vec<bool>,
}

struct Field {
    name: &'static str,
    optional: bool,
    ty: Ty,
}

enum Ty {
    Number(&'static str),
    Text,
    Flag,
    Union(Vec<&'static str>),
    Ranks(&'static str),
    Nullable(Box<Ty>),
    List(Box<Ty>),
    Tuple(Vec<Ty>),
    Object(Vec<Field>),
    Tagged(&'static str, Vec<(&'static str, Vec<Field>)>),
    Record(Box<Ty>),
    Keyed(bool, Vec<&'static str>, Box<Ty>),
    Date(&'static str),
    Named(usize),
}

const NUMBERS: [&str; 12] = [
    "i64", "f64", "number", "i8", "u8", "i16", "u16", "i32", "u32", "u64", "f32", "decimal",
];
const RANKS: [&str; 5] = ["0 | 1 | 7", "1 | -1", "127", "1.5 | -2.25 | 1", "0.1 | 0"];
const FIELDS: [&str; 8] = ["a", "b", "id", "size", "length", "__proto", "é", "$c"];
const WORDS: [&str; 6] = ["on", "off", "a b", "", "é가", "q\"\\"];
const DATES: [&str; 6] = [
    "PlainDate",
    "PlainTime",
    "PlainDateTime",
    "Instant",
    "ZonedDateTime",
    "Duration",
];
const DATE_TEXTS: [&str; 10] = [
    "2026-12-26",
    "10:30",
    "2026-12-26T10:30:00.5",
    "2026-12-26T10:30:00Z",
    "2026-07-01T00:00[America/New_York]",
    "P1DT2H",
    "2026-12-26[Asia/0]",
    "2026-12-26T10:30[+09:00]",
    "2026-02-30",
    "soon",
];
const VALUES: [&str; 44] = [
    "0",
    "-0",
    "1",
    "7",
    "-1",
    "127",
    "128",
    "-128",
    "255",
    "256",
    "65535",
    "65536",
    "4294967295",
    "4294967296",
    "9007199254740993",
    "9223372036854775807",
    "9223372036854775808",
    "18446744073709551615",
    "18446744073709551616",
    "16777217",
    "1.0",
    "1.5",
    "-2.25",
    "0.1",
    "3.14159",
    "0.30000000000000004",
    "12.50",
    "1e3",
    "1.5e1",
    "1E-2",
    "2.5e-8",
    "1e23",
    "1e39",
    "1e400",
    "5e-324",
    "7.038531e-26",
    "01",
    "1.",
    ".5",
    "1e",
    "-",
    "+1",
    "NaN",
    "100000000000000000000",
];
const TEXTS: [&str; 16] = [
    "\"\"",
    "\"a\"",
    "\"on\"",
    "\"é가😀\"",
    "\"\\n\\t\\\"\\\\\\/\"",
    "\"\\u0041\"",
    "\"\\ud83d\\ude00\"",
    "\"\\ud83d\"",
    "\"\\x\"",
    "\"a\nb\"",
    "\"\u{7f}\"",
    "\"\\b\\f\\r\"",
    "\"\\u001f\"",
    "\"a",
    "'a'",
    "\"\\ude00a\"",
];
const OTHERS: [&str; 10] = [
    "null",
    "true",
    "false",
    "[]",
    "{}",
    "[1]",
    "{\"a\":1}",
    "\"on\"",
    "7",
    "nul",
];
const SPACES: [&str; 10] = ["", "", "", "", "", "", " ", "\n", "\t ", "\r\n"];
const PUT: [&str; 12] = ["", "", "\"", ",", "}", "]", "{", "[", "0", " ", ":", "\\"];

fn literal(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c < ' ' => {
                let _ = write!(out, "\\x{:02x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn generate_json(bytes: &[u8]) -> String {
    let mut g = Gen {
        bytes,
        at: 0,
        named: vec![],
    };
    let count = 1 + g.pick(3);
    g.named = (0..count).map(|_| g.pick(4) > 0).collect();
    let types: Vec<Ty> = (0..count).map(|i| g.top(i)).collect();
    let mut out = CELL.to_owned();
    for (i, ty) in types.iter().enumerate() {
        let _ = writeln!(out, "type T{i} = {};\n", shown(ty));
    }
    for (i, ty) in types.iter().enumerate() {
        let texts: Vec<String> = (0..10).map(|_| literal(&g.json(ty, &types))).collect();
        let _ = writeln!(
            out,
            "const TEXTS{i}: readonly string[] = [\n  {},\n];",
            texts.join(",\n  ")
        );
        let sent = if crosses(ty) {
            "cell(read.value).get()"
        } else {
            "read.value"
        };
        let _ = write!(
            out,
            r#"
export function json{i}(): string {{
  const out: string[] = [];
  for (const t of TEXTS{i}) {{
    const read = parseJson<T{i}>(t);
    if (!read.ok) {{
      out.push(read.error.slice(0, 4));
      continue;
    }}
    const v: T{i} = {sent};
    const text = JSON.stringify(v);
    const again = parseJson<T{i}>(text);
    if (again.ok) {{
      const w: T{i} = again.value;
      out.push(JSON.stringify(w) === text ? "same" : "other");
    }}
    out.push(text);
    out.push(JSON.stringify(v, null, {}));
  }}
  return out.join("\n");
}}

"#,
            ["1", "3", "\"--\""][g.pick(3)]
        );
    }
    out
}

fn fields(all: &[Field]) -> String {
    let shown = all.iter().map(|f| {
        let mark = if f.optional { "?" } else { "" };
        format!("{}{mark}: {}", f.name, shown(&f.ty))
    });
    shown.collect::<Vec<_>>().join("; ")
}

fn crosses(ty: &Ty) -> bool {
    let all = |fields: &[Field]| fields.iter().all(|f| crosses(&f.ty));
    match ty {
        Ty::Number(_) | Ty::Text | Ty::Flag | Ty::Union(_) | Ty::Date(_) => true,
        Ty::Nullable(of) | Ty::List(of) | Ty::Record(of) | Ty::Keyed(_, _, of) => crosses(of),
        Ty::Tuple(of) => of.iter().all(crosses),
        Ty::Object(of) => all(of),
        Ty::Tagged(_, cases) => cases.iter().all(|(_, of)| all(of)),
        Ty::Ranks(_) | Ty::Named(_) => false,
    }
}

fn union(names: &[&str]) -> String {
    let names: Vec<String> = names.iter().map(|n| literal(n)).collect();
    names.join(" | ")
}

fn shown(ty: &Ty) -> String {
    match ty {
        Ty::Number(name) | Ty::Ranks(name) => (*name).into(),
        Ty::Text => "string".into(),
        Ty::Flag => "boolean".into(),
        Ty::Union(names) => union(names),
        Ty::Nullable(of) => format!("{} | null", shown(of)),
        Ty::List(of) => format!("({})[]", shown(of)),
        Ty::Tuple(of) => format!("[{}]", of.iter().map(shown).collect::<Vec<_>>().join(", ")),
        Ty::Object(all) => format!("{{ {} }}", fields(all)),
        Ty::Tagged(tag, cases) => {
            let cases = cases
                .iter()
                .map(|(kind, all)| format!("{{ {tag}: {kind}; {} }}", fields(all)));
            cases.collect::<Vec<_>>().join(" | ")
        }
        Ty::Record(of) => format!("Record<string, {}>", shown(of)),
        Ty::Keyed(partial, names, of) => {
            let made = format!("Record<{}, {}>", union(names), shown(of));
            if *partial {
                format!("Partial<{made}>")
            } else {
                made
            }
        }
        Ty::Date(kind) => format!("Temporal.{kind}"),
        Ty::Named(i) => format!("T{i}"),
    }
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

    fn some<T: Copy>(&mut self, of: &[T], least: usize) -> Vec<T> {
        let from = self.pick(of.len());
        let count = least + self.pick(4);
        let turned = of.iter().cycle().skip(from);
        turned.take(count.min(of.len())).copied().collect()
    }

    fn top(&mut self, i: usize) -> Ty {
        match self.pick(3) {
            _ if !self.named[i] => self.ty(0),
            0 => self.tagged(0),
            _ => self.object(0),
        }
    }

    fn fields(&mut self, deep: usize, least: usize) -> Vec<Field> {
        let names = self.some(&FIELDS, least);
        let made = names.into_iter().map(|name| {
            let optional = self.pick(4) == 0;
            let ty = self.ty(deep + 1);
            let optional = optional && !matches!(ty, Ty::Nullable(_));
            Field { name, optional, ty }
        });
        made.collect()
    }

    fn object(&mut self, deep: usize) -> Ty {
        Ty::Object(self.fields(deep, 1))
    }

    fn tagged(&mut self, deep: usize) -> Ty {
        let (tag, kinds): (_, &[&str]) = match self.pick(3) {
            0 => ("ok", &["true", "false"]),
            1 => ("type", &["\"on\"", "\"off\"", "\"a b\""]),
            _ => ("kind", &["\"x\"", "\"y\"", "\"é\""]),
        };
        let cases = kinds.iter().map(|kind| (*kind, self.fields(deep, 0)));
        Ty::Tagged(tag, cases.collect())
    }

    fn ty(&mut self, deep: usize) -> Ty {
        if deep > 3 {
            return Ty::Number(self.one(&NUMBERS));
        }
        match self.pick(21) {
            0..=4 => Ty::Number(self.one(&NUMBERS)),
            5 | 6 => Ty::Text,
            7 => Ty::Flag,
            8 => Ty::Union(self.some(&WORDS, 1)),
            9 | 10 => match self.ty(deep + 1) {
                Ty::Nullable(of) => Ty::Nullable(of),
                Ty::Named(_) => Ty::Nullable(Box::new(Ty::Text)),
                of => Ty::Nullable(Box::new(of)),
            },
            11 | 12 => Ty::List(Box::new(self.ty(deep + 1))),
            13 => Ty::Tuple((0..2 + self.pick(2)).map(|_| self.ty(deep + 1)).collect()),
            14 => self.object(deep),
            15 => self.tagged(deep),
            16 => Ty::Record(Box::new(self.ty(deep + 1))),
            17 => {
                let names = self.some(&WORDS, 1);
                let ty = self.ty(deep + 1);
                let partial = self.pick(2) == 0 && !matches!(ty, Ty::Nullable(_));
                Ty::Keyed(partial, names, Box::new(ty))
            }
            18 => Ty::Date(self.one(&DATES)),
            19 => Ty::Ranks(self.one(&RANKS)),
            _ => match self.pick(self.named.len()) {
                to if self.named[to] => Ty::List(Box::new(Ty::Named(to))),
                _ => Ty::Flag,
            },
        }
    }

    fn json(&mut self, ty: &Ty, types: &[Ty]) -> String {
        let mut out = String::new();
        self.value(ty, types, 0, &mut out);
        if self.pick(5) == 0 {
            let at = self.pick(256) * 7 % (out.len() + 1);
            let at = (at..=out.len()).find(|i| out.is_char_boundary(*i));
            let at = at.unwrap_or(out.len());
            let to = out[at..].chars().next().map_or(at, |c| at + c.len_utf8());
            let put = self.one(&PUT);
            out.replace_range(at..to, put);
        }
        out
    }

    fn space(&mut self, out: &mut String) {
        let space = self.one(&SPACES);
        out.push_str(space);
    }

    fn list<'t>(
        &mut self,
        all: impl Iterator<Item = &'t Ty>,
        types: &[Ty],
        deep: usize,
        out: &mut String,
    ) {
        out.push('[');
        for (i, ty) in all.enumerate() {
            if i > 0 {
                out.push(',');
            }
            self.value(ty, types, deep + 1, out);
        }
        out.push(']');
    }

    fn pairs(
        &mut self,
        mut all: Vec<(String, Option<&Ty>)>,
        types: &[Ty],
        deep: usize,
        out: &mut String,
    ) {
        if self.pick(12) == 0 {
            all.push((literal("more"), None));
        }
        if self.pick(16) == 0
            && let Some(first) = all.first().cloned()
        {
            all.push(first);
        }
        if self.pick(3) == 0 {
            all.reverse();
        }
        out.push('{');
        for (i, (name, ty)) in all.into_iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            self.space(out);
            out.push_str(&name);
            self.space(out);
            out.push(':');
            match ty {
                Some(ty) => self.value(ty, types, deep + 1, out),
                None => out.push_str(self.one(&OTHERS)),
            }
        }
        out.push('}');
    }

    fn there<'t>(&mut self, all: &'t [Field]) -> Vec<(String, Option<&'t Ty>)> {
        let mut out = vec![];
        for f in all {
            let left_out = if f.optional { 2 } else { 24 };
            if self.pick(left_out) + 1 != left_out {
                out.push((literal(f.name), Some(&f.ty)));
            }
        }
        out
    }

    fn value(&mut self, ty: &Ty, types: &[Ty], deep: usize, out: &mut String) {
        self.space(out);
        if self.pick(40) == 39 {
            out.push_str(self.one(&OTHERS));
            return;
        }
        match ty {
            Ty::Ranks(all) if self.pick(3) > 0 => {
                let all: Vec<&str> = all.split(" | ").collect();
                out.push_str(self.one(&all));
            }
            Ty::Number(_) | Ty::Ranks(_) => {
                let odd = self.pick(3) == 0;
                let of = if odd { &VALUES[..] } else { &VALUES[..8] };
                out.push_str(self.one(of));
            }
            Ty::Text => {
                let odd = self.pick(4) == 0;
                let of = if odd { &TEXTS[..] } else { &TEXTS[..7] };
                out.push_str(self.one(of));
            }
            Ty::Flag => out.push_str(self.one(&["true", "false"])),
            Ty::Union(names) => out.push_str(&literal(self.one(names))),
            Ty::Nullable(of) if self.pick(3) > 0 => self.value(of, types, deep, out),
            Ty::Nullable(_) => out.push_str("null"),
            Ty::List(of) => {
                let count = if deep > 6 { 0 } else { self.pick(4) };
                self.list(std::iter::repeat_n(&**of, count), types, deep, out);
            }
            Ty::Tuple(of) => {
                let less = usize::from(self.pick(24) == 23);
                self.list(of[less..].iter(), types, deep, out);
            }
            Ty::Object(all) => {
                let there = self.there(all);
                self.pairs(there, types, deep, out);
            }
            Ty::Tagged(tag, cases) => {
                let (kind, all) = &cases[self.pick(cases.len())];
                let kind = match *kind {
                    "true" => &Ty::Flag,
                    "false" if self.pick(4) == 0 => &Ty::Flag,
                    _ => &Ty::Date(kind),
                };
                let mut there = self.there(all);
                there.insert(0, (literal(tag), Some(kind)));
                self.pairs(there, types, deep, out);
            }
            Ty::Record(of) => {
                let names = self.some(&FIELDS, 0);
                let all = names.iter().map(|n| (literal(n), Some(&**of)));
                self.pairs(all.collect(), types, deep, out);
            }
            Ty::Keyed(partial, names, of) => {
                let less = usize::from(*partial || self.pick(16) == 15);
                let all = names[less..].iter().map(|n| (literal(n), Some(&**of)));
                self.pairs(all.collect(), types, deep, out);
            }
            Ty::Date(kind) if DATES.contains(kind) => {
                let at = DATES.iter().position(|d| d == kind).unwrap_or(0);
                let odd = self.pick(5) == 0;
                let text = if odd {
                    self.one(&DATE_TEXTS)
                } else {
                    DATE_TEXTS[at]
                };
                out.push_str(&literal(text));
            }
            Ty::Date(kind) => out.push_str(kind),
            Ty::Named(i) => self.value(&types[*i], types, deep, out),
        }
        self.space(out);
    }
}
