use std::collections::HashSet;

use crate::check::Checked;
use crate::ir::{Back, Expr, Func, FuncId, Kind, Shape, Stmt, StmtKind, Target, Wait};
use crate::types::Ty;
use crate::typetab::Types;
use crate::visit::{Visit, walk_expr, walk_func, walk_stmt};

use super::shape::Sig;

#[derive(Default)]
pub(crate) struct Throws {
    funcs: Vec<bool>,
    values: Vec<bool>,
    pub(crate) used: bool,
    pub(crate) escapes: bool,
}

#[derive(Default)]
struct Calls {
    throws: bool,
    funcs: Vec<FuncId>,
    values: Vec<usize>,
}

struct Walk<'a> {
    func: &'a Func,
    caught: usize,
    seen: HashSet<usize>,
    used: bool,
    found: Calls,
}

impl Walk<'_> {
    fn called(&mut self, t: Target) {
        if let Target::Func(f) = t
            && self.caught == 0
        {
            self.found.funcs.push(f);
        }
    }

    fn value(&mut self, t: &Ty) {
        if let Ty::Fn(k) = t
            && self.caught == 0
        {
            self.found.values.push(*k);
        }
    }
}

impl<'a> Visit<'a> for Walk<'a> {
    fn stmt(&mut self, s: &'a Stmt) {
        match &s.kind {
            StmtKind::Throw(_) => {
                self.used = true;
                self.found.throws |= self.caught == 0;
            }
            StmtKind::Catch(c) => {
                self.caught += 1;
                self.stmts(&c.body);
                self.caught -= 1;
                self.stmts(&c.handler);
                return;
            }
            StmtKind::Wait(_, Wait::Call(f, _)) => self.called(Target::Func(*f)),
            StmtKind::Wait(_, Wait::Value(f, _)) => self.value(&f.ty),
            _ => {}
        }
        walk_stmt(self, s);
    }

    fn expr(&mut self, x: &'a Expr) {
        match &x.kind {
            Kind::Call(f, _) => self.called(Target::Func(*f)),
            Kind::CallValue(f, _) => self.value(&f.ty),
            Kind::Each(e) => match &e.back {
                Back::Named(t) => self.called(*t),
                Back::Value(f) => self.value(&f.ty),
                Back::Inline(_) => {}
            },
            Kind::Inline(k, _) if self.caught == 0 && self.seen.insert(*k) => {
                let func = self.func;
                self.lam(&func.lams[*k]);
            }
            _ => {}
        }
        walk_expr(self, x);
    }
}

fn uses_throw(f: &Func) -> bool {
    struct Any(bool);
    impl<'a> Visit<'a> for Any {
        fn stmt(&mut self, s: &'a Stmt) {
            self.0 |= matches!(s.kind, StmtKind::Throw(_));
            walk_stmt(self, s);
        }
    }
    let mut any = Any(false);
    walk_func(&mut any, f);
    any.0
}

fn value_sig(t: &Types, k: usize) -> (Sig, bool) {
    let f = &t.fns[k];
    let params = f.params.iter().flat_map(Ty::vals).collect();
    ((params, f.ret.vals()), f.asy)
}

impl Throws {
    pub(crate) fn of(checked: &Checked) -> Throws {
        let t = &checked.types;
        let mut out = Throws {
            funcs: vec![false; checked.funcs.len()],
            values: vec![false; t.fns.len()],
            used: checked.funcs.iter().flatten().any(uses_throw),
            escapes: false,
        };
        if !out.used {
            return out;
        }
        let mut calls = vec![];
        for (k, f) in checked.funcs.iter().enumerate() {
            let Some(func) = f else { continue };
            let mut w = Walk {
                func,
                caught: 0,
                seen: HashSet::new(),
                used: false,
                found: Calls::default(),
            };
            w.stmts(&func.body);
            if let Shape::Named { target, .. } = func.shape {
                w.called(target);
            }
            calls.push((k, w.found));
        }
        let sigs: Vec<_> = (0..t.fns.len()).map(|k| value_sig(t, k)).collect();
        let mut thrown = HashSet::new();
        loop {
            let mut changed = false;
            for (k, c) in &calls {
                let throws = c.throws
                    || c.funcs.iter().any(|f| out.funcs[*f])
                    || c.values.iter().any(|v| thrown.contains(&sigs[*v]));
                if !throws || out.funcs[*k] {
                    continue;
                }
                out.funcs[*k] = true;
                changed = true;
                if let Some(Shape::Value { ty, .. } | Shape::Named { ty, .. }) =
                    checked.funcs[*k].as_ref().map(|f| &f.shape)
                {
                    thrown.insert(sigs[*ty].clone());
                }
            }
            if !changed {
                break;
            }
        }
        for (k, sig) in sigs.iter().enumerate() {
            out.values[k] = thrown.contains(sig);
        }
        out.escapes = out.funcs.contains(&true);
        out
    }

    pub(crate) fn func(&self, f: FuncId) -> bool {
        self.funcs[f]
    }

    pub(crate) fn value(&self, k: usize) -> bool {
        self.values.get(k) == Some(&true)
    }
}
