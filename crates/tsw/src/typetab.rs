use std::rc::Rc;

use crate::types::{ClassDef, FnSig, LitSet, ResDef, Ro, StructDef, Ty, UnionDef};

#[derive(Clone, Default)]
pub(crate) struct Types {
    pub(crate) structs: Vec<Rc<StructDef>>,
    pub(crate) unions: Vec<Rc<UnionDef>>,
    pub(crate) lits: Vec<LitSet>,
    pub(crate) classes: Vec<Rc<ClassDef>>,
    pub(crate) resources: Vec<ResDef>,
    pub(crate) fns: Vec<Rc<FnSig>>,
}

fn ro_name(name: &str, r: Ro) -> String {
    match r {
        Ro::Mut => name.to_owned(),
        Ro::Parts => format!("{name} (a copy whose parts are readonly)"),
        Ro::Deep => format!("Readonly<{name}>"),
    }
}

fn quoted(names: impl Iterator<Item = impl AsRef<str>>, sep: &str) -> String {
    names
        .map(|m| format!("\"{}\"", m.as_ref()))
        .collect::<Vec<_>>()
        .join(sep)
}

impl Types {
    pub(crate) fn name(&self, t: &Ty) -> String {
        match t {
            Ty::Num(n) => n.name().into(),
            Ty::Bool => "boolean".into(),
            Ty::Str => "string".into(),
            Ty::Dec => "decimal".into(),
            Ty::Places => "Places".into(),
            Ty::Void => "void".into(),
            Ty::NullLit => "null".into(),
            Ty::Never => "never".into(),
            Ty::Struct(i, r) => ro_name(&self.structs[*i].name, *r),
            Ty::Union(i, r) => ro_name(&self.unions[*i].name, *r),
            Ty::Variant(u, v, r) => {
                format!(
                    "{} (kind \"{}\")",
                    ro_name(&self.unions[*u].name, *r),
                    self.unions[*u].variants[*v].kind
                )
            }
            Ty::Cases(u, vs, r) => {
                let kinds = vs.iter().map(|v| &self.unions[*u].variants[*v].kind);
                format!(
                    "{} (kind {})",
                    ro_name(&self.unions[*u].name, *r),
                    quoted(kinds, " or ")
                )
            }
            Ty::Array(t, ro, known) => {
                let el = match (known, &**t) {
                    (None, _) => self.name(t),
                    (Some(k), Ty::Null(_)) => format!("{} | null", k.shown(" | ")),
                    (Some(k), _) => k.shown(" | "),
                };
                let el = if el.contains(' ') {
                    format!("({el})")
                } else {
                    el
                };
                if *ro {
                    format!("readonly {el}[]")
                } else {
                    format!("{el}[]")
                }
            }
            Ty::Null(t) if matches!(**t, Ty::Fn(_)) => format!("({}) | null", self.name(t)),
            Ty::Null(t) => format!("{} | null", self.name(t)),
            Ty::Res(i) => self.resources[*i].name.clone(),
            Ty::Lits(i) => self.lits_name(*i),
            Ty::Fn(k) => {
                let ps: Vec<String> = self.fns[*k].params.iter().map(|t| self.name(t)).collect();
                let ret = self.name(&self.fns[*k].ret);
                if self.fns[*k].asy {
                    format!("({}) => Promise<{ret}>", ps.join(", "))
                } else {
                    format!("({}) => {ret}", ps.join(", "))
                }
            }
        }
    }

    pub(crate) fn fn_index(&mut self, f: FnSig) -> usize {
        match self.fns.iter().position(|x| **x == f) {
            Some(k) => k,
            None => {
                self.fns.push(Rc::new(f));
                self.fns.len() - 1
            }
        }
    }

    pub(crate) fn class_of(&self, t: &Ty) -> Option<usize> {
        match t {
            Ty::Struct(i, _) => self.structs[*i].cls,
            _ => None,
        }
    }

    pub(crate) fn assignable(&self, from: &Ty, to: &Ty) -> bool {
        if from == to || *from == Ty::Never {
            return true;
        }
        match (from, to) {
            (Ty::Struct(a, f), Ty::Struct(b, t)) => {
                a == b && self.ro_fits(*f, *t, &self.structs[*a].fields)
            }
            (
                Ty::Union(a, f) | Ty::Variant(a, _, f) | Ty::Cases(a, _, f),
                Ty::Union(b, t) | Ty::Variant(b, _, t) | Ty::Cases(b, _, t),
            ) => {
                let to = self.cases_of(to);
                a == b
                    && self.cases_of(from).iter().all(|v| {
                        to.contains(v) && self.ro_fits(*f, *t, &self.unions[*a].variants[*v].fields)
                    })
            }
            (Ty::Array(a, f, k), Ty::Array(b, t, w)) => {
                let holds = match (k, w) {
                    (_, None) => true,
                    (Some(k), Some(w)) => k.within(w),
                    (None, Some(_)) => false,
                };
                holds
                    && if *t {
                        a.plain() == b.plain() && self.assignable(a, b)
                    } else {
                        !*f && a == b
                    }
            }
            (Ty::Lits(a), Ty::Lits(b)) => self.lits_fit(*a, *b),
            (Ty::Lits(_), Ty::Str) => true,
            (Ty::NullLit, Ty::Null(_)) => true,
            (Ty::Null(a), Ty::Null(b)) => self.assignable(a, b),
            (f, Ty::Null(t)) => self.assignable(f, t),
            _ => false,
        }
    }

    pub(crate) fn cases_of(&self, t: &Ty) -> Vec<usize> {
        match t {
            Ty::Union(u, _) => (0..self.unions[*u].variants.len()).collect(),
            Ty::Variant(_, v, _) => vec![*v],
            Ty::Cases(_, vs, _) => vs.to_vec(),
            Ty::Null(t) => self.cases_of(t),
            _ => vec![],
        }
    }

    pub(crate) fn of_cases(&self, u: usize, vs: &[usize], r: Ro) -> Ty {
        match vs {
            [] => Ty::Never,
            [v] => Ty::Variant(u, *v, r),
            vs if vs.len() == self.unions[u].variants.len() => Ty::Union(u, r),
            vs => Ty::Cases(u, vs.into(), r),
        }
    }

    fn ro_fits(&self, from: Ro, to: Ro, fields: &[(String, Ty)]) -> bool {
        from <= to || (from == Ro::Parts && to == Ro::Mut && self.flat(fields))
    }

    pub(crate) fn flat(&self, fields: &[(String, Ty)]) -> bool {
        fields.iter().all(|(_, t)| t.deep() == *t)
    }

    pub(crate) fn lit_set(&mut self, members: Vec<String>) -> usize {
        if let Some(i) = self.lits.iter().position(|s| s.members == members) {
            return i;
        }
        self.lits.push(LitSet {
            name: None,
            members,
        });
        self.lits.len() - 1
    }

    pub(crate) fn name_lits(&mut self, t: &Ty, name: &str) {
        if let Ty::Lits(i) = t
            && self.lits[*i].name.is_none()
        {
            self.lits[*i].name = Some(name.to_owned());
        }
    }

    pub(crate) fn lits_name(&self, i: usize) -> String {
        match &self.lits[i].name {
            Some(n) => n.clone(),
            None => quoted(self.lits[i].members.iter(), " | "),
        }
    }

    pub(crate) fn lits_list(&self, i: usize) -> String {
        quoted(self.lits[i].members.iter(), ", ")
    }

    pub(crate) fn lits_shape(&self, i: usize) -> String {
        quoted(self.lits[i].members.iter(), " | ")
    }

    pub(crate) fn lit_index(&self, set: usize, text: &str) -> Option<usize> {
        self.lits[set].members.iter().position(|m| m == text)
    }

    pub(crate) fn lits_fit(&self, from: usize, to: usize) -> bool {
        from == to || self.lits_extra(from, to).is_none()
    }

    pub(crate) fn lits_extra(&self, from: usize, to: usize) -> Option<&str> {
        self.lits[from]
            .members
            .iter()
            .find(|m| !self.lits[to].members.contains(m))
            .map(String::as_str)
    }
}
