use super::keyed::{may_miss, simple};
use super::{Field, Gen, Ty, Var};

pub(super) const HEAD: &str = "function peek<T, K extends keyof T>(x: T, k: K): T[K] { return x[k]; }
function put<T, K extends keyof T>(x: T, k: K, v: T[K]): T { x[k] = v; return x; }
function column<T, K extends keyof T>(xs: readonly T[], k: K): T[K][] { return xs.map((x) => x[k]); }
function moved<T extends { readonly a: i64 }>(x: T, by: i64): T { return { ...x, a: x.a + by }; }
function merged<T>(x: T, part: Partial<T>): T { return { ...x, ...part }; }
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
        match first + self.pick(6 - first) {
            0 => self.peeked(&v, &f),
            1 => self.put(&v, &f),
            2 => self.column(&v, &f),
            3 => self.moved(&v),
            4 => self.merged(&v),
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
}
