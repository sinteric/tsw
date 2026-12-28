use super::keyed::{may_miss, simple};
use super::{Field, Gen, Ty, Var};

pub(super) const HEAD: &str = "function peek<T, K extends keyof T>(x: T, k: K): T[K] { return x[k]; }
function put<T, K extends keyof T>(x: T, k: K, v: T[K]): T { x[k] = v; return x; }
function column<T, K extends keyof T>(xs: readonly T[], k: K): T[K][] { return xs.map((x) => x[k]); }
function moved<T extends { readonly a: i64 }>(x: T, by: i64): T { return { ...x, a: x.a + by }; }
function merged<T>(x: T, part: Partial<T>): T { return { ...x, ...part }; }
function changed<T, K extends keyof T>(x: T, k: K, v: T[K]): T { return { ...x, [k]: v }; }
function itself<T>(x: T): T { return x; }
function grouped<T, K extends string>(xs: readonly T[], by: (x: T) => K): Record<K, T[]> {
  const all = {} as Record<K, T[]>;
  for (const x of xs) { (all[by(x)] ??= []).push(x); }
  return all;
}
function least<T, K extends string | i64>(xs: readonly T[], by: (x: T) => K, or: T): T {
  let best = or;
  for (const x of xs) { if (by(x) < by(best)) { best = x; } }
  return best;
}
function told<T>(x: T): string {
  if (typeof x === \"string\") { return `s${x.length}`; }
  if (typeof x === \"number\") { return `n${x}`; }
  if (typeof x === \"boolean\") { return x ? \"t\" : \"f\"; }
  if (x == null) { return \"-\"; }
  return Array.isArray(x) ? \"l\" : \"o\";
}
type Held<T> = { one: T; none: T[]; gone: T | null; more: Held<T>[] };
function held<T>(h: Held<T>): T { return h.none[0] ?? h.gone ?? h.more[0]?.none[0] ?? h.one; }
function by<T>(k: (x: T) => i64): (a: T, b: T) => i64 { return (a, b) => k(a) - k(b); }
function flipped<T>(f: (a: T, b: T) => i64): (a: T, b: T) => i64 { return (a, b) => f(b, a); }
class Kit<S> {
  seen: i64 = 0;
  own: S;
  constructor(own: S) { this.own = own; }
  both<T, U>(x: T, y: U, show: (x: T, y: U, own: S) => string): string {
    this.seen += 1;
    return `${show(x, y, this.own)}${this.seen}`;
  }
  last<T = i64>(...xs: T[]): T | null { return this.#cut(xs, 1)[0] ?? null; }
  #cut<T>(xs: readonly T[], n: i64): T[] { this.seen += n; return xs.slice(-n); }
  turned<T>(f: (own: S) => T): Kit<T> { const kit = new Kit(f(this.own)); kit.seen = this.seen; return kit; }
  static of<T>(x: T): Kit<T> { return new Kit(x); }
}";

fn nullable(f: &Field) -> bool {
    matches!(f.ty, Ty::MaybeText | Ty::MaybeInt)
}

impl Gen<'_> {
    pub(super) fn generic(&mut self) {
        let Some(v) = self.some_var().filter(|v| !v.of.fields.is_empty()) else {
            return;
        };
        let at = self.pick(v.of.fields.len());
        let f = v.of.fields[at].clone();
        let first = if v.of.class { 3 } else { 0 };
        match first + self.pick(16 - first) {
            0 => self.peeked(&v, &f),
            1 => self.put(&v, &f),
            2 => self.column(&v, &f),
            3 => self.moved(&v),
            4 => self.merged(&v),
            5 => self.methods(&v, &f),
            6 => self.captures(&v, &f),
            7 => self.again(&v, &f),
            8 => self.within(&v, &f),
            9 => self.beside(&v, &f),
            10 => self.ordered(&v, &f),
            11 => self.renamed(&v),
            12 => self.changed(&v, &f),
            13 => self.placed(),
            14 => self.grouped(&v, &f),
            _ => self.line(&format!("out.push(told({}.{}));", v.name, f.name)),
        }
    }

    fn peeked(&mut self, v: &Var, f: &Field) {
        let (x, n) = (&v.name, f.name);
        if simple(f.ty) {
            let or = if may_miss(f.ty) { " ?? \"-\"" } else { "" };
            self.line(&format!("out.push(`${{peek({x}, \"{n}\"){or}}}`);"));
        }
    }

    fn beside(&mut self, v: &Var, f: &Field) {
        let one = format!("{}.{}", v.name, f.name);
        let more = match self.pick(3) {
            0 => "[]".to_owned(),
            1 => format!("[{{ one: {one}, none: [], gone: null, more: [] }}]"),
            _ => format!("[{{ one: {one}, none: [{one}], gone: null, more: [] }}]"),
        };
        self.line(&format!(
            "out.push(told(held({{ one: {one}, none: [], gone: null, more: {more} }})));"
        ));
    }

    fn ordered(&mut self, v: &Var, f: &Field) {
        let (x, n) = (&v.name, f.name);
        let list = format!("[{x}, {x}]");
        match f.ty {
            Ty::Int if self.chance(50) => {
                self.line(&format!(
                    "out.push({list}.sort(flipped(by((x) => x.{n}))).map((x) => x.{n}).map(String).join());"
                ));
            }
            Ty::Int => self.line(&format!(
                "out.push({list}.toSorted(by((x) => x.{n})).map((x) => Boolean(x.{n})).map(String).join());"
            )),
            Ty::Text => self.line(&format!(
                "out.push([\"k\", ...{list}.map((x) => x.{n}), \"\", \"a\"].sort().join(\"|\"));"
            )),
            _ => {}
        }
    }

    fn renamed(&mut self, v: &Var) {
        if !v.of.copies() {
            return;
        }
        let fields = v.of.fields.iter().filter(|f| f.ty == Ty::Int);
        let names: Vec<_> = fields.map(|f| f.name).collect();
        if let [first, .., last] = names[..] {
            let (k, at) = (self.name("k"), self.pick(9));
            self.line(&format!("const {k} = n > {at} ? \"{first}\" : \"{last}\";"));
            let value = format!("{{ ...{}, [{k}]: {at} }}", v.name);
            self.declare(&value, &v.of, false, v.exact);
        }
    }

    fn changed(&mut self, v: &Var, f: &Field) {
        if !v.of.copies() || f.ty.always().is_some() {
            return;
        }
        let value = self.value(f.ty, "n");
        let value = format!("changed({}, \"{}\", {value})", v.name, f.name);
        self.declare(&value, &v.of, false, v.exact);
    }

    fn placed(&mut self) {
        let (_, r) = self.some_record();
        let one = self.literal(&r, None);
        if self.chance(50) {
            self.declare(&format!("itself({one})"), &r, true, true);
        } else {
            let two = self.literal(&r, None);
            let xs = self.name("xs");
            self.line(&format!(
                "const {xs}: {}[] = itself([{one}, {two}]);",
                r.shown
            ));
            self.declare(&format!("{xs}[1]!"), &r, false, true);
        }
        let (words, by) = (self.name("words"), self.pick(9));
        self.line(&format!(
            "const {words}: ReadonlySet<\"a\" | \"b\" | \"c\"> = new Set([\"a\", n > {by} ? \"b\" : \"c\"]);"
        ));
        self.line(&format!(
            "out.push(`${{[...{words}].join()}}${{{words}.has(\"b\")}}`);"
        ));
    }

    fn grouped(&mut self, v: &Var, f: &Field) {
        let (x, shown) = (&v.name, super::read("x", f));
        self.line(&format!(
            "for (const [k, xs] of Object.entries(grouped([{x}, {x}], (x) => `{shown}`))) {{ out.push(`${{k}}:${{xs.length}}`); }}"
        ));
    }

    fn put(&mut self, v: &Var, f: &Field) {
        if !f.kept {
            let value = self.value(f.ty, "n");
            self.line(&format!("put({}, \"{}\", {value});", v.name, f.name));
        }
    }

    fn column(&mut self, v: &Var, f: &Field) {
        let (x, n) = (&v.name, f.name);
        if f.ty.plain() {
            self.line(&format!("out.push(column([{x}, {x}], \"{n}\").join());"));
        }
        if matches!(f.ty, Ty::Int | Ty::Text) {
            self.line(&format!(
                "out.push(`${{least([{x}], (x) => x.{n}, {x}).{n}}}`);"
            ));
        }
    }

    fn moved(&mut self, v: &Var) {
        if v.of.copies() && v.of.field("a").is_some_and(|f| f.ty == Ty::Int) {
            let by = self.pick(9);
            let value = format!("moved({}, {by})", v.name);
            self.declare(&value, &v.of, false, v.exact);
        }
    }

    fn merged(&mut self, v: &Var) {
        if !v.of.copies() || v.of.fields.iter().any(nullable) {
            return;
        }
        let mut parts = vec![];
        for f in &v.of.fields {
            if self.chance(40) {
                let value = self.value(f.ty, "n");
                parts.push(format!("{}: {value}", f.name));
            }
        }
        let value = format!("merged({}, {{ {} }})", v.name, parts.join(", "));
        self.declare(&value, &v.of, false, v.exact);
    }

    fn methods(&mut self, v: &Var, f: &Field) {
        let (x, n, shown) = (&v.name, f.name, super::read("x", f));
        let kit = self.name("kit");
        let made = match self.pick(3) {
            0 => format!("Kit.of({x})"),
            1 => format!("Kit.of(n).turned((n) => n + {x}.{n}.length).turned(() => {x})"),
            _ => format!("new Kit({x})"),
        };
        let made = if f.ty == Ty::Text {
            made
        } else {
            made.replace(&format!(" + {x}.{n}.length"), "")
        };
        self.line(&format!("const {kit} = {made};"));
        self.line(&format!(
            "out.push({kit}.both({x}, n, (x, y, own) => `{shown}${{y}}${{told(own)}}`));"
        ));
        if self.chance(50) {
            self.line(&format!(
                "out.push(`${{told({kit}.last({x}, {x}))}}${{{kit}.last(\"a\", \"b\") ?? \"\"}}${{{kit}.last() ?? -1}}`);"
            ));
        }
    }

    fn captures(&mut self, v: &Var, f: &Field) {
        let (x, shown) = (&v.name, super::read("x", f));
        let (g, sum) = (self.name("g"), self.name("sum"));
        let by = self.pick(9);
        self.line(&format!("let {sum} = {by};"));
        let own = super::read(x, f);
        let body = format!("{{ {sum} += n; out.push(`${{show(x)}}{own}${{{sum}}}`); return x; }}");
        if self.chance(50) {
            self.line(&format!(
                "const {g} = <T,>(x: T, show: (x: T) => string): T => {body};"
            ));
        } else {
            self.line(&format!(
                "function {g}<T>(x: T, show: (x: T) => string): T {body}"
            ));
        }
        self.line(&format!("{g}({x}, (x) => `{shown}`);"));
        self.line(&format!(
            "out.push(`${{{g}({sum}, (x) => `${{x}}`)}}${{{g}(\"t\", (x) => x).length}}`);"
        ));
        if self.chance(50) {
            let late = self.name("late");
            self.line(&format!(
                "const {late} = (by: i64) => {g}(by, (x) => `${{x + 1}}`) + {sum};"
            ));
            self.line(&format!("out.push(`${{{late}({by})}}`);"));
        }
    }

    fn again(&mut self, v: &Var, f: &Field) {
        let (x, shown) = (&v.name, super::read("x", f));
        let g = self.name("g");
        let left = self.pick(4);
        let own = if self.chance(50) {
            super::read(x, f)
        } else {
            String::new()
        };
        self.line(&format!(
            "function {g}<T>(xs: T[], show: (x: T) => string, left: i64): string {{ const x = xs[0]; if (left <= 0 || x == null) {{ return `{own}`; }} return `${{show(x)}}${{{g}([x, ...xs], show, left - 1)}}`; }}"
        ));
        self.line(&format!(
            "out.push({g}([{x}], (x) => `{shown}`, {left}) + {g}([1.5], (x) => `${{x}}`, 2));"
        ));
    }

    fn within(&mut self, v: &Var, f: &Field) {
        let (x, shown) = (&v.name, super::read("x", f));
        let g = self.name("g");
        self.line(&format!(
            "const {g} = <T,>(x: T, show: (x: T) => string): string => {{ const two = <U,>(y: U): [T, U] => [x, y]; const [a, b] = two(n); const [c, d] = two({x}); return `${{show(a)}}${{b}}${{show(c)}}${{told(d)}}`; }};"
        ));
        self.line(&format!(
            "out.push({g}({x}, (x) => `{shown}`) + {g}(n, (x) => `${{x}}`));"
        ));
    }
}
