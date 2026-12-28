use std::collections::{HashMap, HashSet};

use wasm_encoder::{BlockType, Instruction as I, ValType};

use crate::ir::{EachOp, Expr, Func, Kind, LocalId, Place, Stmt, StmtKind};
use crate::layout::{F_APPEND, F_SETTLE};
use crate::types::Ty;
use crate::visit::{Visit, each_part, walk_expr, walk_stmt};

use super::Out;

#[derive(Default)]
struct Loops {
    depth: u32,
    made: HashMap<LocalId, u32>,
    grown: HashSet<LocalId>,
}

impl Loops {
    fn inside(&mut self, walk: impl FnOnce(&mut Self)) {
        self.depth += 1;
        walk(self);
        self.depth -= 1;
    }
}

impl<'a> Visit<'a> for Loops {
    fn stmt(&mut self, s: &'a Stmt) {
        match &s.kind {
            StmtKind::Let(id, _) => {
                self.made.insert(*id, self.depth);
            }
            StmtKind::Set(Place::Local(id), x)
                if added(*id, x).is_some()
                    && self.depth > self.made.get(id).copied().unwrap_or(0) =>
            {
                self.grown.insert(*id);
            }
            _ => {}
        }
        if matches!(s.kind, StmtKind::Loop(_) | StmtKind::Each(_)) {
            self.inside(|l| walk_stmt(l, s));
        } else {
            walk_stmt(self, s);
        }
    }

    fn expr(&mut self, x: &'a Expr) {
        let repeats = match &x.kind {
            Kind::Each(e) => e.op != EachOp::Sort,
            Kind::Walk(_) => true,
            _ => false,
        };
        if repeats {
            self.inside(|l| walk_expr(l, x));
        } else {
            walk_expr(self, x);
        }
    }
}

fn added(id: LocalId, x: &Expr) -> Option<&[Expr]> {
    let Kind::Join(parts) = &x.kind else {
        return None;
    };
    let (first, rest) = parts.split_first()?;
    let own = matches!(first.kind, Kind::Local(l) if l == id);
    (own && !rest.iter().any(|x| may_use(id, x))).then_some(rest)
}

fn may_use(id: LocalId, x: &Expr) -> bool {
    let mut found = false;
    each_part(x, |x| {
        found |= match &x.kind {
            Kind::Local(l) => *l == id,
            Kind::Inline(..) | Kind::After(..) | Kind::Each(_) | Kind::Walk(_) => true,
            _ => false,
        };
    });
    found
}

fn grown(f: &Func) -> HashSet<LocalId> {
    let mut loops = Loops::default();
    loops.inside(|l| {
        for lam in &f.lams {
            l.lam(lam);
        }
    });
    loops.stmts(&f.body);
    loops
        .grown
        .retain(|id| !f.locals[*id].cell && f.locals[*id].ty == Ty::Str);
    loops.grown
}

impl<'c> Out<'c> {
    pub(crate) fn find_grown(&mut self, f: &Func) {
        let mut ids: Vec<LocalId> = grown(f).into_iter().collect();
        ids.sort_unstable();
        self.own.clear();
        for id in ids {
            let at = self.tmp(ValType::I32);
            self.own.insert(id, at);
        }
    }

    pub(crate) fn settle(&mut self, id: LocalId) {
        let Some(own) = self.own.get(&id).copied() else {
            return;
        };
        self.e(I::LocalGet(own));
        self.e(I::If(BlockType::Empty));
        self.e(I::LocalGet(own));
        self.e(I::Call(self.fb + F_SETTLE));
        self.e(I::I32Const(0));
        self.e(I::LocalSet(own));
        self.e(I::End);
    }

    pub(crate) fn look_at(&mut self, x: &'c Expr) {
        match x.kind {
            Kind::Local(id) if self.own.contains_key(&id) => {
                let at = self.var(id);
                self.e(I::LocalGet(at));
            }
            _ => self.expr(x),
        }
    }

    pub(crate) fn look_before(&mut self, x: &'c Expr, next: &'c Expr) {
        match x.kind {
            Kind::Local(id) if may_use(id, next) => self.expr(x),
            _ => self.look_at(x),
        }
    }

    pub(crate) fn grow(&mut self, id: LocalId, x: &'c Expr) -> bool {
        let (Some(own), Some(rest)) = (self.own.get(&id).copied(), added(id, x)) else {
            return false;
        };
        let parts: Vec<u32> = rest
            .iter()
            .map(|x| {
                self.expr(x);
                let part = self.tmp(ValType::I32);
                self.e(I::LocalSet(part));
                part
            })
            .collect();
        let at = self.var(id);
        for part in parts {
            let next = self.tmp(ValType::I32);
            for i in [
                I::LocalGet(at),
                I::LocalGet(part),
                I::LocalGet(own),
                I::Call(self.fb + F_APPEND),
                I::LocalSet(next),
                I::LocalGet(own),
                I::LocalGet(next),
                I::LocalGet(next),
                I::LocalGet(at),
                I::I32Eq,
                I::Select,
                I::LocalSet(own),
                I::LocalGet(next),
                I::LocalSet(at),
            ] {
                self.e(i);
            }
        }
        self.uses_append = true;
        true
    }
}
