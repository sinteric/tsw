use super::{Field, Gen, Ty};

pub(super) fn simple(t: Ty) -> bool {
    let of = t.always().unwrap_or(t);
    of.plain()
        || matches!(
            of,
            Ty::MaybeText | Ty::MaybeInt | Ty::Three | Ty::Two | Ty::Rank | Ty::High | Ty::Rate
        )
}

pub(super) fn may_miss(t: Ty) -> bool {
    t.always().is_some() || matches!(t, Ty::MaybeText | Ty::MaybeInt)
}

fn set_by_key(at: &str, t: Ty) -> Option<String> {
    Some(match t {
        Ty::Int => format!("{at} += 3; {at}++;"),
        Ty::Text => format!("{at} += \"k\";"),
        Ty::Flag => format!("{at} = !{at};"),
        Ty::Float => format!("{at} /= 2;"),
        Ty::MaybeText | Ty::OptText => format!("{at} ??= \"kv\";"),
        Ty::MaybeInt | Ty::OptInt => format!("{at} ??= 9; {at} ||= 8;"),
        Ty::Rank => format!("{at} = {at} === 3 ? 1 : 3;"),
        Ty::Three => format!("{at} = {at} === \"z\" ? \"x\" : \"z\";"),
        _ => return None,
    })
}

#[derive(Clone)]
pub(super) struct Listed {
    name: String,
    rows: bool,
    fixed: bool,
}

impl Gen<'_> {
    fn some_names(&mut self, from: &[Field]) -> Vec<&'static str> {
        let mut names: Vec<_> = from.iter().map(|f| f.name).collect();
        let count = 1 + self.pick(names.len().min(4));
        let mut out = vec![];
        for _ in 0..count {
            let at = self.pick(names.len());
            out.push(names.swap_remove(at));
        }
        out
    }

    fn key(&mut self, names: &[&str]) -> String {
        let (k, from) = (self.name("k"), self.pick(9));
        let mut value = format!("\"{}\"", names[0]);
        for (i, n) in names.iter().enumerate().skip(1) {
            value = format!("n > {} ? \"{n}\" : {value}", from + i);
        }
        self.line(&format!("const {k} = {value};"));
        k
    }

    pub(super) fn keyed(&mut self) {
        let Some(v) = self.some_var() else {
            return;
        };
        let x = &v.name;
        let fields = v.of.fields.iter().filter(|f| simple(f.ty));
        let fields: Vec<Field> = fields.cloned().collect();
        if fields.is_empty() {
            return;
        }
        let names = self.some_names(&fields);
        let miss = fields
            .iter()
            .any(|f| names.contains(&f.name) && may_miss(f.ty));
        let or = if miss { " ?? \"-\"" } else { "" };
        if self.chance(50) {
            let k = self.key(&names);
            self.line(&format!("out.push(`${{{x}[{k}]{or}}}`);"));
        } else {
            let all: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
            let all = all.join(", ");
            self.line(&format!(
                "for (const k of [{all}] as const) {{ out.push(`${{k}}${{{x}[k]{or}}}`); }}"
            ));
        }
        let first = self.pick(fields.len());
        let first = &fields[first];
        let same = fields.iter().filter(|f| f.ty == first.ty && !f.kept);
        let same: Vec<Field> = same.cloned().collect();
        if same.is_empty() {
            return;
        }
        let names = self.some_names(&same);
        let key = if self.chance(20) {
            format!("\"{}\"", names[0])
        } else {
            self.key(&names)
        };
        if let Some(line) = set_by_key(&format!("{x}[{key}]"), first.ty) {
            self.line(&line);
        }
    }
    fn row(&mut self) -> String {
        let int = self.pick(9);
        let p = if self.chance(40) {
            format!("{int}.{}", 1 + self.pick(9))
        } else {
            int.to_string()
        };
        let q = ["a", "b", "c"][self.pick(3)];
        let v = ["1", "2.5", "0"][self.pick(3)];
        let mut fields = [
            format!("p: {p}"),
            format!("q: \"{q}\""),
            format!("at: {{ v: {v}, on: {} }}", self.chance(50)),
        ];
        let first = self.pick(3);
        fields.rotate_left(first);
        format!("{{ {} }}", fields.join(", "))
    }

    pub(super) fn table(&mut self) {
        let t = self.name("t");
        let own = self.name("row");
        let row = self.row();
        let fixed = if self.chance(60) { " as const" } else { "" };
        self.line(&format!("const {own} = {row}{fixed};"));
        let (one, other) = (self.row(), self.row());
        self.line(&format!(
            "const {t} = {{ one: {one}, other: {other}, own: {own} }}{fixed};"
        ));
        let k = self.key(&["one", "other", "own"]);
        let read =
            |x: &str| format!("out.push(`${{{x}.p / 2}}${{{x}.q}}${{{x}.at.v}}${{{x}.at.on}}`);");
        self.line(&read(&format!("{t}[{k}]")));
        let r = self.name("r");
        match self.pick(3) {
            0 => {
                let next = self.row();
                self.line(&format!(
                    "for (const {r} of [{own}, {t}.other, {next}{fixed}]) {{ {} }}",
                    read(&r)
                ));
            }
            1 => {
                self.line(&format!("const {r} = n > 3 ? {t}.one : {t}.other;"));
                self.line(&read(&r));
            }
            _ => {
                self.line(&format!("const {r} = (n > 3 ? {t}.other : null) ?? {own};"));
                self.line(&read(&r));
            }
        }
    }

    pub(super) fn constant(&mut self) {
        let name = self.name("LISTED");
        let rows = self.chance(40);
        let mut parts = vec![];
        for key in ["b", "\"10\"", "k2", "\"2\"", "a", "\"x y\""] {
            if self.chance(50) {
                let value = match self.pick(5) {
                    _ if rows => self.row(),
                    0 => format!("{}.5", self.pick(9)),
                    1 => "\"t\"".to_owned(),
                    2 => self.chance(50).to_string(),
                    _ => self.pick(9).to_string(),
                };
                parts.push(format!("{key}: {value}"));
            }
        }
        if parts.is_empty() {
            return;
        }
        let first = self.pick(parts.len());
        parts.rotate_left(first);
        let fixed = self.chance(50);
        let mut from = self.lists.iter().rev();
        let from = from.find(|t| t.rows == rows && (!rows || t.fixed == fixed));
        if let Some(from) = from.cloned().filter(|_| self.chance(40)) {
            parts.insert(0, format!("...{}", from.name));
        }
        self.line(&format!(
            "const {name} = {{ {} }}{};",
            parts.join(", "),
            if fixed { " as const" } else { "" }
        ));
        if self.chance(40) {
            self.line(&format!("const OF_{name} = Object.values({name});"));
            self.lists.push(Listed {
                name: name.clone(),
                rows,
                fixed,
            });
            self.line(&format!(
                "function of_{name}(): string {{ let out = \"\"; for (const v of OF_{name}) {{ out += `${{{}}}`; }} return out; }}",
                if rows { "v.p / 2" } else { "v" }
            ));
        } else {
            self.lists.push(Listed {
                name: name.clone(),
                rows,
                fixed,
            });
            self.line(&format!(
                "function of_{name}(): string {{ return Object.keys({name}).join(); }}"
            ));
        }
    }

    pub(super) fn listed(&mut self) {
        let at = self.pick(self.lists.len());
        let Some(Listed { name, rows, .. }) = self.lists.get(at).cloned() else {
            return;
        };
        let shown = if rows {
            "${v.p / 2}${v.q}${v.at.v}"
        } else {
            "${typeof v}${v}"
        };
        let line = match self.pick(4) {
            0 => format!("out.push(of_{name}());"),
            1 => {
                format!(
                    "for (const k of Object.keys({name})) {{ const v = {name}[k]; out.push(`${{k}}{shown}`); }}"
                )
            }
            2 => {
                format!(
                    "out.push(Object.values({name}).toReversed().map((v) => `{shown}`).join());"
                )
            }
            _ => {
                format!(
                    "for (const [k, v] of Object.entries({name})) {{ if (k.length > n) {{ out.push(`${{k}}{shown}`); }} }}"
                )
            }
        };
        self.line(&line);
    }
}
