use crate::ir::Target;
use crate::types::Ty;

use super::flow::Flow;
use super::{C, Check, Name};

pub(crate) enum Made<'s> {
    Type((&'s str, Vec<Ty>), Ty),
    Fn((&'s str, Vec<Ty>)),
    Named((Target, usize)),
}

struct FrameMark {
    locals: usize,
    lams: usize,
    fns: usize,
    caps: usize,
    sets: usize,
}

pub(crate) struct Mark {
    pub(crate) diags: usize,
    failed: usize,
    numbers: usize,
    widened: usize,
    made: usize,
    jobs: usize,
    funcs: usize,
    structs: usize,
    unions: usize,
    inline_structs: usize,
    inline_unions: usize,
    lits: usize,
    params: usize,
    asks: usize,
    classes: usize,
    resources: usize,
    hosts: usize,
    frames: Vec<FrameMark>,
    pub(crate) flow: Option<Flow>,
}

impl Check<'_> {
    pub(crate) fn mark(&self) -> Mark {
        Mark {
            diags: self.diags.len(),
            failed: self.failed,
            numbers: self.numbers.len(),
            widened: self.widened.len(),
            made: self.made.len(),
            jobs: self.jobs.len(),
            funcs: self.done.len(),
            structs: self.t.structs.len(),
            unions: self.t.unions.len(),
            inline_structs: self.inline_structs.len(),
            inline_unions: self.inline_unions.len(),
            lits: self.t.lits.len(),
            params: self.t.params.borrow().len(),
            asks: self.asks.len(),
            classes: self.t.classes.len(),
            resources: self.t.resources.len(),
            hosts: self.hosts.len(),
            frames: self
                .frames
                .iter()
                .map(|f| FrameMark {
                    locals: f.locals.len(),
                    lams: f.lams.len(),
                    fns: f.fns.len(),
                    caps: f.closure.as_ref().map_or(0, |c| c.caps.len()),
                    sets: f.sets.len(),
                })
                .collect(),
            flow: self.frames.last().map(|f| f.flow.clone()),
        }
    }

    pub(crate) fn undo(&mut self, m: &Mark) {
        self.diags.truncate(m.diags);
        self.failed = m.failed;
        self.numbers.truncate(m.numbers);
        self.widened.truncate(m.widened);
        for made in self.made.drain(m.made..) {
            match made {
                Made::Type(key, t) => {
                    self.ty_insts.remove(&key);
                    if self.inst_args.get(&t) == Some(&key) {
                        self.inst_args.remove(&t);
                    }
                }
                Made::Fn(key) => {
                    self.fn_insts.remove(&key);
                }
                Made::Named(key) => {
                    self.named.remove(&key);
                }
            }
        }
        self.jobs.truncate(m.jobs);
        for f in m.funcs..self.done.len() {
            self.defaults.remove(&f);
            self.guards.remove(&f);
            self.open.remove(&f);
        }
        self.t.untyped.retain(|_, f| *f < m.funcs);
        self.field_values.retain(|(c, _), _| *c < m.classes);
        self.through.retain(|t| t.func < m.funcs);
        self.late.retain(|l| l.func < m.funcs);
        self.passes.retain(|f| *f < m.funcs);
        self.beginners.retain(|_, f| *f < m.funcs);
        self.together = self.together.filter(|t| t.made_before(m.funcs));
        self.open_methods.retain(|f, _| *f < m.funcs);
        self.done.truncate(m.funcs);
        self.sigs.truncate(m.funcs);
        self.t.structs.truncate(m.structs);
        self.t.unions.truncate(m.unions);
        self.inline_structs.truncate(m.inline_structs);
        self.inline_unions.truncate(m.inline_unions);
        self.union_parts.truncate(m.inline_unions);
        self.t.lits.truncate(m.lits);
        self.t.params.borrow_mut().truncate(m.params);
        self.asks.truncate(m.asks);
        self.t.classes.truncate(m.classes);
        self.t.resources.truncate(m.resources);
        self.hosts.truncate(m.hosts);
        let funcs = m.funcs;
        for (f, at) in self.frames.iter_mut().zip(&m.frames) {
            if f.locals.len() > at.locals || f.fns.len() > at.fns {
                f.names.retain(|_, n| match n {
                    Name::Var(v) => v.id < at.locals,
                    Name::Lam(k) => *k < at.fns,
                    Name::Gen(_) | Name::Bad => true,
                });
            }
            f.lets.retain(|(id, _)| *id < at.locals);
            f.declared.retain(|(id, _)| *id < at.locals);
            f.this = f.this.filter(|id| *id < at.locals);
            f.locals.truncate(at.locals);
            f.lams.truncate(at.lams);
            f.fns.truncate(at.fns);
            f.made.retain(|m| m.before(at.fns, funcs));
            f.sets.truncate(at.sets);
            if let Some(c) = &mut f.closure {
                c.caps.truncate(at.caps);
            }
        }
        if let (Some(f), Some(flow)) = (self.frames.last_mut(), &m.flow) {
            f.flow = flow.clone();
        }
    }
}

impl<'s> Check<'s> {
    pub(crate) fn tried<T>(&mut self, f: impl FnOnce(&mut Self) -> C<T>) -> Option<T> {
        let m = self.mark();
        let failed = self.failed;
        match f(self) {
            Ok(t) if self.failed == failed => Some(t),
            _ if !self.needs.is_empty() => None,
            _ => {
                self.undo(&m);
                None
            }
        }
    }
}
