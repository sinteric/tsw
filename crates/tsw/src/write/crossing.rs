use std::collections::{HashMap, HashSet};

use crate::check::Checked;
use crate::crossed::Crossed;
use crate::ir::{Back, Expr, Kind, Stmt, StmtKind, Wait};
use crate::types::Ty;
use crate::typetab::Types;
use crate::visit::{Visit, walk_expr, walk_func, walk_stmt};
use crate::wit::{FuncType, Wit, call_export_name};

#[derive(Default)]
pub(crate) struct Crossing {
    pub(crate) fns: Vec<usize>,
    one: HashMap<usize, usize>,
    bare: HashSet<usize>,
}

impl Crossing {
    pub(crate) fn of(checked: &Checked) -> Crossing {
        let t = &checked.types;
        let mut all = Crossed::of(t, &checked.hosts, &checked.exports, &checked.funcs).fns;
        all.sort_unstable();
        let mut out = Crossing::default();
        out.bare.extend(all.iter().map(|k| t.bare_fn(*k)));
        let mut named = HashMap::new();
        for k in all {
            out.add(t, k, &mut named);
        }
        let mut called = Called::default();
        for f in checked.funcs.iter().flatten() {
            walk_func(&mut called, f);
        }
        let mut called: Vec<usize> = called.0.into_iter().collect();
        called.retain(|k| out.bare.contains(&t.bare_fn(*k)));
        called.sort_unstable();
        for k in called {
            out.add(t, k, &mut named);
        }
        out
    }

    fn add(&mut self, t: &Types, k: usize, named: &mut HashMap<String, usize>) {
        let first = *named.entry(call_export_name(&func_type(t, k))).or_insert(k);
        if first == k && !self.one.contains_key(&k) {
            self.fns.push(k);
        }
        self.one.insert(k, first);
    }

    pub(crate) fn one(&self, t: &Types, k: usize) -> Option<usize> {
        let one = self.one.get(&k).copied();
        assert!(
            one.is_some() || !self.crosses(t, k),
            "a function that crosses is called by a type of its own"
        );
        one
    }

    pub(crate) fn crosses(&self, t: &Types, k: usize) -> bool {
        self.bare.contains(&t.bare_fn(k))
    }

    pub(crate) fn like(&self, t: &Types, k: usize) -> impl Iterator<Item = usize> {
        let bare = t.bare_fn(k);
        let all = self.fns.iter().copied();
        all.filter(move |x| t.bare_fn(*x) == bare)
    }

    pub(crate) fn alike(&self) -> impl Iterator<Item = (usize, usize)> {
        let pairs = self.one.iter().map(|(k, first)| (*k, *first));
        pairs.filter(|(k, first)| k != first)
    }
}

#[derive(Default)]
struct Called(HashSet<usize>);

impl Called {
    fn value(&mut self, t: &Ty) {
        if let Ty::Fn(k) = t {
            self.0.insert(*k);
        }
    }
}

impl<'a> Visit<'a> for Called {
    fn stmt(&mut self, s: &'a Stmt) {
        if let StmtKind::Wait(_, Wait::Value(f, _)) = &s.kind {
            self.value(&f.ty);
        }
        walk_stmt(self, s);
    }

    fn expr(&mut self, x: &'a Expr) {
        let back = match &x.kind {
            Kind::Each(e) => Some(&e.back),
            Kind::Walk(w) => Some(&w.back),
            _ => None,
        };
        if let Kind::CallValue(f, _) = &x.kind {
            self.value(&f.ty);
        } else if let Some(Back::Value(f)) = back {
            self.value(&f.ty);
        }
        walk_expr(self, x);
    }
}

pub(crate) fn func_type(t: &Types, k: usize) -> FuncType {
    match t.final_wit(&Ty::Fn(k)) {
        Some(Wit::Func(f)) => *f,
        _ => unreachable!("a function that crosses has a type there"),
    }
}
