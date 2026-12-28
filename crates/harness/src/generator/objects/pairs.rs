use super::{Gen, Ty};

const KINDS: [Ty; 4] = [Ty::Int, Ty::Float, Ty::Text, Ty::Flag];

impl Gen<'_> {
    fn changed_part(&mut self, p: &str, kinds: &[Ty]) -> String {
        if self.chance(40) {
            return String::new();
        }
        let j = self.pick(kinds.len());
        let value = self.value(kinds[j], "n");
        format!("{p}[{j}] = {value};")
    }

    pub(super) fn paired(&mut self) {
        let count = 2 + self.pick(3);
        let one = self.chance(40).then(|| KINDS[self.pick(4)]);
        let kinds: Vec<Ty> = (0..count)
            .map(|_| one.unwrap_or(KINDS[self.pick(4)]))
            .collect();
        let types: Vec<&str> = kinds.iter().map(|t| t.shown()).collect();
        let values: Vec<String> = kinds.iter().map(|t| self.value(*t, "n")).collect();
        let (types, values) = (types.join(", "), values.join(", "));
        let p = self.name("p");
        self.line(&format!("const {p}: [{types}] = [{values}];"));
        for _ in 0..1 + self.pick(4) {
            self.read_pair(&p, &kinds);
        }
        if kinds.iter().all(|t| *t == Ty::Int) {
            let (q, by) = (self.name("q"), self.pick(5));
            self.line(&format!(
                "const {q} = {p}.map((x, i) => x * {by} - i) as [{types}];\n{q}[1] += {by};\nout.push({q}.join());"
            ));
        }
        self.line(&format!("out.push({p}.join(\"/\"));"));
        if self.chance(40) {
            self.widened();
        }
    }

    fn widened(&mut self) {
        let (m, s, k) = (self.name("m"), self.name("s"), self.pick(5));
        self.line(&format!(
            "const {m} = new Map([[\"a\", 0], [\"b\", {k}]]);\n{m}.set(\"b\", ({m}.get(\"b\") ?? 0) + {k}.5);"
        ));
        self.line(&format!(
            "const {s} = new Set([0, {k}]);\nfor (const [, v] of {m}) {s}.add(v / 2);"
        ));
        self.line(&format!(
            "out.push(`${{[...{m}.values()].join()}} ${{[...{s}].join()}}`);"
        ));
    }

    fn read_pair(&mut self, p: &str, kinds: &[Ty]) {
        let change = self.changed_part(p, kinds);
        let place = self.pick(5);
        let line = match self.pick(9) {
            0 | 1 => {
                format!("for (const x of {p}) {{ {change} out.push(`${{typeof x}}${{x}}`); }}")
            }
            2 => format!(
                "out.push({p}.map((x, i) => {{ {change} return `${{i}}${{x}}`; }}).join());"
            ),
            3 => format!(
                "out.push({p}.filter((x, i) => {{ {change} return i !== {place}; }}).join());"
            ),
            4 => format!("{p}.forEach((x) => {{ out.push(`${{x}}`); {change} }});"),
            5 => format!(
                "out.push({p}.reduce((s, x) => {{ {change} return `${{s}}${{x}}`; }}, \"\"));"
            ),
            6 => {
                let rest = self.name("rest");
                format!(
                    "{{ const [first, ...{rest}] = {p}; {change} out.push(`${{first}}:${{{rest}.join()}}:${{[...{p}, ...{rest}].length}}`); }}"
                )
            }
            7 => format!(
                "{{ const at = {p}[(n + {place}) % 5]; out.push(at === null ? \"none\" : `${{at}}`); }}"
            ),
            _ => {
                let of = kinds[self.pick(kinds.len())];
                let value = self.value(of, "n");
                format!("out.push(`${{{p}.indexOf({value})}}${{{p}.includes({value})}}`);")
            }
        };
        self.line(&line);
    }
}
