use super::{Gen, Ty};

const OWN: [&str; 6] = ["and", "or", "not", "user", "team", "size"];
const PLAIN: [Ty; 5] = [Ty::Int, Ty::Text, Ty::Flag, Ty::Float, Ty::MaybeText];

#[derive(Clone, Copy, PartialEq)]
enum Part {
    One(Ty),
    Kids,
    Kid,
}

#[derive(Clone)]
struct Case {
    shown: String,
    parts: Vec<(&'static str, Part)>,
}

impl Case {
    fn has(&self, name: &str) -> bool {
        self.parts.iter().any(|(n, _)| *n == name)
    }
}

pub(super) struct Told {
    name: String,
    cases: Vec<Case>,
}

#[derive(Clone, Copy)]
enum Does {
    Show,
    Poke,
    Copy,
}

impl Gen<'_> {
    pub(super) fn told_union(&mut self) {
        let name = format!("Told{}", self.told.len());
        let count = 2 + self.pick(3);
        let mut sets: Vec<Vec<&'static str>> = vec![];
        while sets.len() < count {
            let at = sets.len();
            let mut own = vec![OWN[at]];
            if self.chance(25) {
                own.push(OWN[(at + 1 + self.pick(4)) % OWN.len()]);
            }
            own.sort_unstable();
            if at + 1 == count && self.chance(40) {
                own.clear();
            }
            if sets.contains(&own) {
                own = vec![OWN[at]];
            }
            sets.push(own);
        }
        let shared: Vec<&'static str> = ["a", "b"][..self.pick(3)].to_vec();
        let mut cases = vec![];
        for (i, own) in sets.into_iter().enumerate() {
            let mut parts = vec![];
            for n in shared.iter().copied().chain(own) {
                let part = match self.pick(8) {
                    0 if OWN.contains(&n) => Part::Kids,
                    1 if OWN.contains(&n) => Part::Kid,
                    k => Part::One(PLAIN[k % PLAIN.len()]),
                };
                let at = self.pick(parts.len() + 1);
                parts.insert(at, (n, part));
            }
            if parts.is_empty() {
                parts.push(("mark", Part::One(Ty::Int)));
            }
            let fields: Vec<String> = parts
                .iter()
                .map(|(n, p)| format!("{n}: {}", part_type(*p, &name)))
                .collect();
            let text = format!("{{ {} }}", fields.join("; "));
            let shown = match self.pick(3) {
                0 => text,
                1 => {
                    self.line(&format!("type {name}M{i} = {text};"));
                    format!("{name}M{i}")
                }
                _ => {
                    self.line(&format!("interface {name}M{i} {text}"));
                    format!("{name}M{i}")
                }
            };
            cases.push(Case { shown, parts });
        }
        let all: Vec<&str> = cases.iter().map(|c| &c.shown[..]).collect();
        self.line(&format!("type {name} = {};", all.join(" | ")));
        let told = Told { name, cases };
        for (does, prefix, ret) in [
            (Does::Show, "show", "string".to_owned()),
            (Does::Poke, "poke", "void".to_owned()),
            (Does::Copy, "copy", told.name.clone()),
        ] {
            let body = self.steps(&told.cases, does, &told);
            self.line(&format!(
                "function {prefix}{0}(x: {0}, n: i64): {ret} {{\n{body}}}",
                told.name
            ));
        }
        let some: Vec<String> = (0..3).map(|_| self.told_literal(&told, 1, "4")).collect();
        self.line(&format!(
            "const {0}S: readonly {0}[] = [{1}];",
            told.name,
            some.join(", ")
        ));
        self.told.push(told);
    }

    fn steps(&mut self, left: &[Case], does: Does, of: &Told) -> String {
        if let [one] = left {
            return self.leaf(one, does, of);
        }
        let names: Vec<&str> = OWN.iter().copied().filter(|n| splits(left, n)).collect();
        let name = names[self.pick(names.len())];
        let (is, not): (Vec<Case>, Vec<Case>) = left.iter().cloned().partition(|c| c.has(name));
        let (is, not) = (self.steps(&is, does, of), self.steps(&not, does, of));
        match self.pick(3) {
            _ if matches!(does, Does::Poke) => {
                format!("if (\"{name}\" in x) {{\n{is}}} else {{\n{not}}}\n")
            }
            0 => format!("if (\"{name}\" in x) {{\n{is}}} else {{\n{not}}}\n"),
            1 => format!("if (!(\"{name}\" in x)) {{\n{not}}} else {{\n{is}}}\n"),
            _ => format!("if (\"{name}\" in x) {{\n{is}}}\n{not}"),
        }
    }

    fn leaf(&mut self, one: &Case, does: Does, of: &Told) -> String {
        let name = &of.name;
        match does {
            Does::Show => {
                let read = |(n, p): &(&str, Part)| match p {
                    Part::One(Ty::MaybeText) => format!("{n}=${{x.{n} ?? \"none\"}};"),
                    Part::One(_) => format!("{n}=${{x.{n}}};"),
                    Part::Kids => {
                        format!("{n}=[${{x.{n}.map((y) => show{name}(y, n)).join()}}];")
                    }
                    Part::Kid => {
                        format!("{n}=(${{x.{n} === null ? \"\" : show{name}(x.{n}, n)}});")
                    }
                };
                let shown: String = one.parts.iter().map(read).collect();
                format!("return `{shown}`;\n")
            }
            Does::Poke => {
                let mut out = vec![];
                for (n, p) in &one.parts {
                    if self.chance(50) {
                        continue;
                    }
                    let line = match p {
                        Part::One(t) => format!("x.{n} = {};\n", self.value(*t, "n")),
                        Part::Kids => {
                            let k = self.told_literal(of, 0, "n");
                            format!("for (const y of x.{n}) poke{name}(y, n);\nx.{n}.push({k});\n")
                        }
                        Part::Kid => format!("x.{n} = {};\n", self.told_literal(of, 0, "n")),
                    };
                    out.push(line);
                }
                out.concat()
            }
            Does::Copy => {
                let (n, p) = one.parts[self.pick(one.parts.len())];
                let value = self.told_value(p, of, 0, "n");
                match self.pick(3) {
                    0 => format!("return {{ ...x, {n}: {value} }};\n"),
                    1 => format!("const {{ {n}, ...rest }} = x;\nreturn {{ ...rest, {n} }};\n"),
                    _ => "return x;\n".to_owned(),
                }
            }
        }
    }

    fn told_value(&mut self, part: Part, of: &Told, deep: usize, n: &str) -> String {
        match part {
            Part::One(t) => self.value(t, n),
            Part::Kids => {
                let count = if deep == 0 { 0 } else { self.pick(3) };
                let all: Vec<String> = (0..count)
                    .map(|_| self.told_literal(of, deep - 1, n))
                    .collect();
                format!("[{}]", all.join(", "))
            }
            Part::Kid if deep == 0 || self.chance(40) => "null".to_owned(),
            Part::Kid => self.told_literal(of, deep - 1, n),
        }
    }

    fn told_literal(&mut self, of: &Told, deep: usize, n: &str) -> String {
        let one = of.cases[self.pick(of.cases.len())].clone();
        self.case_literal(&one, of, deep, n)
    }

    fn case_literal(&mut self, one: &Case, of: &Told, deep: usize, n: &str) -> String {
        let mut parts: Vec<String> = vec![];
        for (name, p) in &one.parts {
            let value = self.told_value(*p, of, deep, n);
            let at = self.pick(parts.len() + 1);
            parts.insert(at, format!("{name}: {value}"));
        }
        format!("{{ {} }}", parts.join(", "))
    }

    pub(super) fn told_apart(&mut self) {
        if self.told.is_empty() {
            return self.tagged();
        }
        let at = self.pick(self.told.len());
        let of = self.told.swap_remove(at);
        self.told_use(&of);
        self.told.push(of);
    }

    fn told_use(&mut self, of: &Told) {
        let name = &of.name;
        let (x, xs, k) = (self.name("t"), self.name("ts"), self.pick(9));
        let (a, b) = (self.told_literal(of, 2, "n"), self.told_literal(of, 1, "n"));
        self.line(&format!(
            "const {xs}: {name}[] = [n > {k} ? {a} : {b}];\nconst {x} = {xs}[0]!;"
        ));
        let wide = self.told_wide(of);
        self.line(&format!(
            "{xs}.push({wide});\nfor (const y of {name}S) out.push(show{name}(y, n));\nfor (const y of {xs}) out.push(show{name}(y, n));"
        ));
        for _ in 0..1 + self.pick(4) {
            self.told_step(of, &x, &xs);
        }
        self.line(&format!(
            "out.push({xs}.map((y) => show{name}(y, n)).join(\"/\"));"
        ));
    }

    fn told_wide(&mut self, of: &Told) -> String {
        let one = of.cases[self.pick(of.cases.len())].clone();
        let (w, more) = (self.name("w"), self.pick(9));
        let made = self.case_literal(&one, of, 1, "n");
        let fields: Vec<String> = one
            .parts
            .iter()
            .map(|(n, p)| format!("{n}: {}", part_type(*p, &of.name)))
            .collect();
        let line = match self.pick(3) {
            0 => format!("const {w}: {} = {made};", one.shown),
            1 => format!(
                "const {w}S: {} = {made};\nconst {w}: {{ more: i64; {} }} = {{ ...{w}S, more: {more} }};",
                one.shown,
                fields.join("; ")
            ),
            _ => return made,
        };
        self.line(&line);
        w
    }

    fn told_step(&mut self, of: &Told, x: &str, xs: &str) {
        let name = &of.name;
        let own: Vec<&'static str> = OWN
            .iter()
            .copied()
            .filter(|n| splits(&of.cases, n))
            .collect();
        let has = own[self.pick(own.len())];
        let (y, k) = (self.name("y"), self.pick(5));
        let line = match self.pick(12) {
            0 => format!("out.push(`${{{xs}.filter((y) => \"{has}\" in y).length}}`);"),
            1 => {
                format!("for (const y of {xs}) if (!(\"{has}\" in y)) out.push(show{name}(y, 1));")
            }
            2 => format!("poke{name}({x}, n + {k});"),
            3 => format!("{xs}.push(copy{name}({x}, {k}));"),
            4 => {
                let read = self.name("read");
                format!(
                    "const {y}: {name} = {x};\nconst {read} = parseJson<{name}>(JSON.stringify({y}));\nout.push({read}.ok ? show{name}({read}.value, n) + JSON.stringify({y}) : {read}.error);"
                )
            }
            5 => {
                let other = own[self.pick(own.len())];
                let read = self.name("read");
                format!(
                    "const {read} = parseJson<{name}>(`{{\"{has}\": ${{n}}, \"a\": \"q\", \"{other}\": [], \"b\": null}}`);\nout.push(`${{{read}.ok}}`);"
                )
            }
            6 => format!(
                "const {y}: {name} | string | null = n > {k} ? {x} : n === {k} ? null : \"none\";\nout.push({y} === null ? \"null\" : typeof {y} === \"string\" ? {y} : \"{has}\" in {y} ? \"{has}\" : show{name}({y}, n));"
            ),
            7 => format!(
                "const {y} = new Map<string, {name}>([[\"k\", {x}]]);\nfor (const [k, v] of {y}) out.push(k + show{name}(v, n));"
            ),
            8 => format!(
                "const {y} = cell({x});\npoke{name}({x}, n);\nout.push(show{name}({y}.get(), n));\n{xs}.push({y}.get());"
            ),
            9 => format!(
                "const {y}: ({name} | string | null)[] = [null, {x}, \"t\", ...{xs}];\nfor (const y of cell({y}).get()) out.push(y === null ? \"-\" : typeof y === \"string\" ? y : show{name}(y, n));"
            ),
            10 => format!(
                "const {y} = cell(new Map<i64, {name}[]>([[n, {xs}]])).get().get(n) ?? [];\nout.push({y}.map((y) => show{name}(copy{name}(y, {k}), n)).join());"
            ),
            _ => format!(
                "const {y} = {xs}.find((y) => \"{has}\" in y) ?? null;\nif ({y} !== null) out.push(show{name}({y}, n));"
            ),
        };
        self.line(&line);
    }
}

fn splits(cases: &[Case], name: &str) -> bool {
    let having = cases.iter().filter(|c| c.has(name)).count();
    having > 0 && having < cases.len()
}

fn part_type(p: Part, name: &str) -> String {
    match p {
        Part::One(t) => t.shown().to_owned(),
        Part::Kids => format!("{name}[]"),
        Part::Kid => format!("{name} | null"),
    }
}
