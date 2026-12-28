use super::{Gen, Record, Var};

#[derive(Clone)]
pub(super) struct Lender {
    at: usize,
    of: Record,
    one: String,
    rows: String,
    picks: String,
    some: String,
    by: String,
    walk: String,
}

impl Gen<'_> {
    pub(super) fn lender(&mut self) {
        let (at, of) = self.some_record();
        let made: Vec<String> = (0..1 + self.pick(3))
            .map(|k| {
                let fields = self.fields_of(&of, &format!("{}", k + 4));
                format!("{{ {} }}", fields.join(", "))
            })
            .collect();
        let name = |g: &mut Self, prefix: &str| g.name(prefix);
        let l = Lender {
            at,
            one: name(self, "ONE"),
            rows: name(self, "ROWS"),
            picks: name(self, "picks"),
            some: name(self, "some"),
            by: name(self, "by"),
            walk: name(self, "walk"),
            of,
        };
        let t = &l.of.shown;
        self.line(&format!("const {}: {t} = {};", l.one, made[0]));
        self.line(&format!(
            "const {}: ({t})[] = [{}];",
            l.rows,
            made.join(", ")
        ));
        let (picks, some, by, walk) = (&l.picks, &l.some, &l.by, &l.walk);
        let test = self.pick(3);
        let line = match self.pick(4) {
            0 => format!(
                "function {picks}(a: {t}, b: {t}, n: i64): {t} {{ return n > {test} ? a : b; }}"
            ),
            1 => format!(
                "function {picks}(a: {t}, b: {t}, n: i64): {t} {{ let c = a; if (n > {test}) c = b; return c; }}"
            ),
            2 => format!(
                "function {picks}(a: {t}, b: {t}, n: i64): {t} {{ return n > {test} ? {picks}(b, a, n - 1) : a; }}"
            ),
            _ => format!(
                "function {picks}(a: {t}, b: {t}, n: i64): {t} {{ function up(x: {t}, k: i64): {t} {{ return k > {test} ? down(b, k - 1) : x; }} function down(x: {t}, k: i64): {t} {{ return k > {test} ? up(a, k - 1) : x; }} return up(a, n); }}"
            ),
        };
        self.line(&line);
        let line = match self.pick(4) {
            0 => format!(
                "function {some}(xs: ({t})[], n: i64): ({t})[] {{ const out: ({t})[] = []; for (const x of xs) if (out.length <= n) out.push(x); return out; }}"
            ),
            1 => format!(
                "function {some}(xs: ({t})[], n: i64): ({t})[] {{ return xs.filter((x, i) => i !== n); }}"
            ),
            2 => format!(
                "function {some}(xs: ({t})[], n: i64): ({t})[] {{ let last: ({t}) | null = null; for (const x of xs) last = x; return last === null ? [] : [last, ...xs.slice(n % 2)]; }}"
            ),
            _ => format!(
                "function {some}(xs: ({t})[], n: i64): ({t})[] {{ return [...xs].reverse(); }}"
            ),
        };
        self.line(&line);
        self.line(&format!("function {by}(xs: ({t})[]): Map<i64, {t}> {{ const out = new Map<i64, {t}>(); for (const [i, x] of xs.entries()) out.set(i * 3, x); return out; }}"));
        self.line(&format!("function* {walk}(xs: ({t})[]): Generator<{t}> {{ for (const x of xs) {{ yield x; }} yield* xs; }}"));
        self.lenders.push(l);
    }

    fn lent_or_own(&mut self, l: &Lender) -> (String, bool) {
        match self.fitting(&l.of) {
            Some(v) if self.chance(50) => (v, false),
            _ if self.chance(30) => (format!("{}[0]!", l.rows), true),
            _ => (l.one.clone(), true),
        }
    }

    fn seen(&mut self, l: &Lender, x: &str, fixed: bool) {
        let at = l.at;
        if !fixed {
            self.line(&format!("poke{at}({x});"));
        }
        self.line(&format!("out.push(show{at}({x}));"));
    }

    pub(super) fn lend(&mut self) {
        let k = self.pick(self.lenders.len());
        let l = self.lenders[k].clone();
        let (a, fixed) = self.lent_or_own(&l);
        let (b, other) = self.lent_or_own(&l);
        let (n, v) = (self.pick(4), self.name("v"));
        let rows = match self.pick(3) {
            0 => format!("[{a}, {b}]"),
            1 => l.rows.clone(),
            _ => format!("[...{}, {a}]", l.rows),
        };
        match self.pick(6) {
            0 | 1 => {
                self.line(&format!("const {v} = {}({a}, {b}, n % 3 + {n});", l.picks));
                self.seen(&l, &v, fixed || other);
                if !fixed && !other {
                    let of = l.of.clone();
                    self.vars.push(Var {
                        name: v,
                        of,
                        exact: false,
                    });
                }
            }
            2 => {
                self.line(&format!("const {v} = {}({rows}, {n});", l.some));
                self.line(&format!("{v}.pop(); out.push(`${{{v}.length}}`);"));
                self.line(&format!("for (const x of {v}) out.push(show{}(x));", l.at));
            }
            3 => {
                let more = self.fields_of(&l.of, "n").join(", ");
                self.line(&format!("const {v} = {}({rows});", l.by));
                self.line(&format!("{v}.set({n}, {{ {more} }}); {v}.delete(0);"));
                self.line(&format!(
                    "for (const [k, x] of {v}) out.push(`${{k}}` + show{}(x));",
                    l.at
                ));
            }
            4 => {
                self.line(&format!("for (const x of {}({rows})) {{ out.push(show{}(x)); if (out.length > 40) break; }}", l.walk, l.at));
            }
            _ => {
                self.line(&format!(
                    "out.push({rows}.map(show{}).join() + {}.map((x) => show{}(x)).join());",
                    l.at, l.rows, l.at
                ));
            }
        }
    }
}
