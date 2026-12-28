use std::fmt::Write as _;

use super::CELL;

const HEAD: &str = "declare function loadNum(id: i64): Promise<i64>;
declare function laterText(f: () => string): void;

function same<T>(x: T): T {
  return x;
}

";
const BEFORE: [&str; 5] = ["", "v", "#", "<", "é"];
const BETWEEN: [&str; 6] = ["-", ":", "px", "/", "가", "\\n"];
const AFTER: [&str; 5] = ["", "", "%", "px", ">"];
const MOST: usize = 200;
const WORDS: [&str; 4] = ["auto", "none", "", "all"];

#[derive(Clone)]
enum Part {
    Text,
    Number,
    Whole,
    Side,
    Few,
    Flag,
    Of(usize),
}

#[derive(Clone)]
struct Form {
    start: &'static str,
    parts: Vec<(Part, &'static str)>,
}

struct Named {
    forms: Vec<Form>,
    word: Option<&'static str>,
    count: usize,
}

struct Gen<'a> {
    bytes: &'a [u8],
    at: usize,
    out: String,
    types: Vec<Named>,
    fresh: usize,
}

pub fn generate_text_types(bytes: &[u8]) -> String {
    let mut g = Gen {
        bytes,
        at: 1,
        out: format!("{CELL}{HEAD}"),
        types: vec![],
        fresh: 0,
    };
    for _ in 0..=g.pick(3) {
        g.named();
    }
    for t in 0..g.types.len() {
        g.readers(t);
    }
    for k in 0..=g.pick(2) {
        g.function(k);
    }
    g.waiting();
    g.out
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

    fn name(&mut self, prefix: &str) -> String {
        self.fresh += 1;
        format!("{prefix}{}", self.fresh)
    }

    fn named(&mut self) {
        let known = self.types.len();
        let forms: Vec<Form> = (0..=self.pick(2)).map(|_| self.form(known)).collect();
        let word = (self.pick(2) == 0).then(|| self.one(&WORDS));
        let mut all: Vec<String> = forms.iter().map(written).collect();
        all.extend(word.map(|w| format!("\"{w}\"")));
        let _ = writeln!(self.out, "type T{known} = {};", all.join(" | "));
        let count = 1 + forms.iter().map(|f| self.count(f)).sum::<usize>();
        self.types.push(Named { forms, word, count });
        let fixed = self.value(known, true);
        let _ = writeln!(self.out, "const C{known}: T{known} = {fixed};\n");
    }

    fn count(&self, form: &Form) -> usize {
        let one = |part: &Part| match part {
            Part::Text | Part::Number | Part::Whole => 1,
            Part::Side | Part::Flag => 2,
            Part::Few => 3,
            Part::Of(t) => self.types[*t].count,
        };
        form.parts.iter().map(|(part, _)| one(part)).product()
    }

    fn form(&mut self, known: usize) -> Form {
        let count = 1 + self.pick(3);
        let mut start = self.one(&BEFORE);
        let mut parts = vec![];
        for i in 0..count {
            let part = match self.pick(8) {
                0 => Part::Text,
                1 | 2 => Part::Number,
                3 => Part::Side,
                4 => Part::Few,
                5 => Part::Flag,
                6 if known > 0 => Part::Of(self.pick(known)),
                _ => Part::Whole,
            };
            let after = match i + 1 == count {
                true => self.one(&AFTER),
                false => self.one(&BETWEEN),
            };
            parts.push((part, after));
        }
        if let [(Part::Text, "")] = parts[..] {
            start = "#";
        }
        let form = Form { start, parts };
        match self.count(&form) > MOST {
            true => self.form(0),
            false => form,
        }
    }

    fn value(&mut self, t: usize, fixed: bool) -> String {
        if let Some(word) = self.types[t].word
            && self.pick(4) == 0
        {
            return format!("\"{word}\"");
        }
        let form = self.pick(self.types[t].forms.len());
        let form = self.types[t].forms[form].clone();
        format!("`{}`", self.filled(&form, fixed))
    }

    fn filled(&mut self, form: &Form, fixed: bool) -> String {
        let mut text = form.start.to_owned();
        for (part, after) in &form.parts {
            text += &self.part(part, fixed);
            text += after;
        }
        text
    }

    fn part(&mut self, part: &Part, fixed: bool) -> String {
        let fixed = fixed || self.pick(4) == 0;
        let turn = self.pick(4);
        let own = match part {
            Part::Text => ["x", "", "나a", "Z z"],
            Part::Number => ["1.5", "0", "20", "3."],
            Part::Whole => ["7", "0", "12", "007"],
            Part::Side => ["left", "up", "left", "up"],
            Part::Few => ["0", "10", "2", "0"],
            Part::Flag => ["true", "false", "true", "false"],
            Part::Of(t) => return self.inner(*t, fixed),
        };
        let made = match part {
            Part::Text => ["s", "s.slice(1)", "i", "s + s"],
            Part::Number => ["x", "i", "x / 3", "x * x"],
            Part::Whole => ["i", "s.length", "i % 7", "-j"],
            Part::Side => ["i > 1 ? \"left\" : \"up\""; 4],
            Part::Few => ["i > 1 ? 10 : j > 0 ? 2 : 0"; 4],
            Part::Flag | Part::Of(_) => ["i > j", "s === \"\"", "x > 1.5", "true"],
        };
        match fixed {
            true => own[turn].to_owned(),
            false => format!("${{{}}}", made[turn]),
        }
    }

    fn inner(&mut self, t: usize, fixed: bool) -> String {
        let form = self.types[t].forms[0].clone();
        match (fixed, self.types[t].word) {
            (true, Some(word)) if self.pick(3) == 0 => word.to_owned(),
            (false, _) if self.pick(2) == 0 => format!("${{C{t}}}"),
            _ => self.filled(&form, fixed),
        }
    }

    fn readers(&mut self, t: usize) {
        let word = match self.types[t].word {
            Some(w) => {
                format!("  if (x === \"{w}\") {{\n    return \"=\" + x.toUpperCase();\n  }}\n")
            }
            None => String::new(),
        };
        let more = self.one(&[
            "x.slice(1)",
            "`${x}${x.length}`",
            "x.split(\"-\").join(\"+\")",
            "`${x}${x.startsWith(\"v\")}`",
        ]);
        let order = self.one(&["a < b", "a >= b", "a === b", "a !== b"]);
        let _ = writeln!(
            self.out,
            "function read{t}(x: T{t}): string {{
{word}  const rest: T{t} = x;
  return rest === C{t} ? \"C\" : {more};
}}

function test{t}(a: T{t}, b: T{t} | null): string {{
  return b === null ? \"null\" : `${{a === b}} ${{{order}}}`;
}}

function parsed{t}(text: string): string {{
  const from: {{ t: string }} = {{ t: text }};
  const r = parseJson<{{ t: T{t} }}>(JSON.stringify(from));
  return r.ok ? \"ok \" + read{t}(r.value.t) : \"no\";
}}
"
        );
    }

    fn function(&mut self, k: usize) {
        let _ = write!(
            self.out,
            "export function f{k}(i: i64, j: i64, x: f64, s: string): string {{\n  let out = \"\";\n"
        );
        for _ in 0..3 + self.pick(7) {
            self.stmt();
        }
        self.out.push_str("  return out;\n}\n\n");
    }

    fn changed(&mut self, t: usize) -> String {
        let v = self.value(t, false);
        let how = self.one(&[
            ".slice(1)",
            ".slice(0, i % 9)",
            ".slice(0, -1)",
            ".replace(\"-\", \"\")",
            ".replace(\"-\", \"--\")",
            ".concat(\"1\")",
            ".concat(\".5e3\")",
            ".toUpperCase()",
            ".repeat(2)",
            ".trim()",
        ]);
        format!("({v}){how}")
    }

    fn stmt(&mut self) {
        let t = self.pick(self.types.len());
        let v = self.name("v");
        let (a, b, c) = (
            self.value(t, false),
            self.value(t, false),
            self.value(t, false),
        );
        let changed = self.changed(t);
        let s = match self.pick(16) {
            0 => format!("const {v}: T{t} = {a};\n  out += read{t}({v});"),
            1 => format!(
                "let {v}: T{t} = {a};\n  for (let k = 0; k < 3; k += 1) {{\n    if (k > i) {v} = {b};\n    out += read{t}({v});\n  }}"
            ),
            2 => format!(
                "const {v}: T{t}[] = [{a}, C{t}];\n  {v}.push({b});\n  out += {v}.map(read{t}).join();\n  out += `${{{v}.sort().indexOf({c})}}`;"
            ),
            3 => format!(
                "const {v} = new Map<T{t}, i64>([[C{t}, 1]]);\n  {v}.set({a}, i).set({b}, j);\n  for (const [k, n] of {v}) out += `${{read{t}(k)}}=${{n}};`;\n  out += `${{{v}.get({c}) ?? -1}}`;"
            ),
            4 => format!(
                "const {v} = new Set<T{t}>([{a}, {b}]);\n  out += `${{{v}.size}}${{{v}.has({c})}}`;"
            ),
            5 => format!(
                "const {v}: {{ t: T{t} | null; u: string }} = {{ t: i > 1 ? {a} : null, u: {b} }};\n  out += test{t}({c}, {v}.t) + JSON.stringify({v});"
            ),
            6 => format!(
                "const {v} = cell<T{t}>({a});\n  {v}.set({b});\n  out += read{t}({v}.get());"
            ),
            7 => format!(
                "const {v} = cell<{{ t: T{t}; all: (T{t} | null)[] }}>({{ t: {a}, all: [{b}, null] }}).get();\n  out += read{t}({v}.t) + {v}.all.map((t) => test{t}({v}.t, t)).join();"
            ),
            8 => format!(
                "const {v}: unknown = {{ t: {a} }};\n  out += JSON.stringify({v}) + read{t}(same<T{t}>({b}));"
            ),
            9 => format!(
                "const {v}: T{t} = {a};\n  const g{v} = (y: T{t}, z: T{t}): string => read{t}(y) + z;\n  out += g{v}({b}, C{t}) + g{v}(C{t}, {c});\n  laterText(() => `${{read{t}({v})}}${{i}}`);"
            ),
            10 if self.pick(3) == 0 => {
                format!("const {v} = ({changed}) as T{t};\n  out += read{t}({v});")
            }
            11 => format!(
                "const {v}: Partial<Record<T{t}, i64>> = {{ [C{t}]: i, [{a}]: 2 }};\n  {v}[{b}] = j;\n  delete {v}[{c}];\n  out += Object.keys({v}).map(read{t}).join() + JSON.stringify({v});"
            ),
            12 => format!(
                "const {v} = cell<Partial<Record<T{t}, i64>>>({{ [{a}]: 1 }});\n  const all{v}: Partial<Record<T{t}, i64>> = {{ ...{v}.get(), [{b}]: 2 }};\n  out += `${{JSON.stringify(all{v})}}${{all{v}[{c}] ?? 3}}`;"
            ),
            _ => format!("out += parsed{t}({changed});"),
        };
        let _ = writeln!(self.out, "  {s}\n  out += \"|\";");
    }

    fn waiting(&mut self) {
        let t = self.pick(self.types.len());
        let (a, b, c) = (
            self.value(t, false),
            self.value(t, false),
            self.value(t, false),
        );
        let _ = write!(
            self.out,
            "export async function waits(i: i64, x: f64, s: string): Promise<string> {{
  const j = (await loadNum(i)) % 9;
  const held: T{t}[] = [{a}, C{t}];
  let last: T{t} = {b};
  held.push(last);
  await loadNum(j);
  last = {c};
  return `${{j}}` + held.map(read{t}).join() + test{t}(last, held[2] ?? null);
}}
"
        );
    }
}

fn written(form: &Form) -> String {
    let mut text = format!("`{}", form.start);
    for (part, after) in &form.parts {
        let part = match part {
            Part::Text => "string",
            Part::Number => "number",
            Part::Whole => "i64",
            Part::Side => "\"left\" | \"up\"",
            Part::Few => "0 | 2 | 10",
            Part::Flag => "boolean",
            Part::Of(t) => {
                let _ = write!(text, "${{T{t}}}{after}");
                continue;
            }
        };
        let _ = write!(text, "${{{part}}}{after}");
    }
    text + "`"
}
