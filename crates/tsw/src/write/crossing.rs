use std::collections::HashMap;

use crate::check::Checked;
use crate::types::{Ro, Ty};
use crate::typetab::Types;
use crate::wit::{FuncType, Wit, call_export_name};

#[derive(Default)]
pub(crate) struct Crossing {
    pub(crate) fns: Vec<usize>,
    one: HashMap<usize, usize>,
}

impl Crossing {
    pub(crate) fn of(checked: &Checked) -> Crossing {
        let t = &checked.types;
        let mut found = Found::new(t);
        for h in &checked.hosts {
            found.all(h.params.iter().chain([&h.ret]));
        }
        for e in &checked.exports {
            let f = checked.funcs[e.func].as_ref();
            let f = f.expect("an exported function has a body");
            found.all(f.params.iter().map(|p| &f.locals[*p].ty).chain([&f.ret]));
        }
        let mut all = found.fns;
        all.sort_unstable();
        let mut out = Crossing::default();
        let mut named = HashMap::new();
        for k in all {
            let first = *named.entry(call_export_name(&func_type(t, k))).or_insert(k);
            if first == k {
                out.fns.push(k);
            }
            out.one.insert(k, first);
        }
        out
    }

    pub(crate) fn one(&self, t: &Types, k: usize) -> Option<usize> {
        self.one.get(&t.bare_fn(k)).copied()
    }

    pub(crate) fn alike(&self) -> impl Iterator<Item = (usize, usize)> {
        let pairs = self.one.iter().map(|(k, first)| (*k, *first));
        pairs.filter(|(k, first)| k != first)
    }
}

pub(crate) fn func_type(t: &Types, k: usize) -> FuncType {
    match t.wit(&Ty::Fn(k)) {
        Some(Wit::Func(f)) => *f,
        _ => unreachable!("a function that crosses has a type there"),
    }
}

pub(crate) fn fns_among<'t>(t: &'t Types, ts: impl IntoIterator<Item = &'t Ty>) -> Vec<usize> {
    let mut found = Found::new(t);
    found.all(ts);
    found.fns
}

struct Found<'t> {
    t: &'t Types,
    fns: Vec<usize>,
    seen: Vec<Ty>,
}

impl<'t> Found<'t> {
    fn new(t: &'t Types) -> Found<'t> {
        Found {
            t,
            fns: vec![],
            seen: vec![],
        }
    }

    fn all(&mut self, ts: impl IntoIterator<Item = &'t Ty>) {
        for t in ts {
            self.ty(t);
        }
    }

    fn ty(&mut self, t: &Ty) {
        match t {
            Ty::Fn(k) => {
                let k = self.t.bare_fn(*k);
                if self.fns.contains(&k) {
                    return;
                }
                self.fns.push(k);
                let ft = &self.t.fns[k];
                for p in ft.params.iter().chain([&ft.ret]) {
                    self.ty(p);
                }
            }
            Ty::Array(x, ..) | Ty::Null(x, _) => self.ty(x),
            Ty::Struct(i, _) => {
                let key = Ty::Struct(*i, Ro::Mut);
                if self.seen.contains(&key) {
                    return;
                }
                self.seen.push(key);
                for (_, f) in self.t.fields(*i) {
                    self.ty(f);
                }
            }
            Ty::Union(u, _) | Ty::Cases(u, _, _) => {
                let key = Ty::Union(*u, Ro::Mut);
                if self.seen.contains(&key) {
                    return;
                }
                self.seen.push(key);
                for v in &self.t.unions[*u].variants {
                    for (_, f) in self.t.fields(*v) {
                        self.ty(f);
                    }
                }
            }
            _ => {}
        }
    }
}
