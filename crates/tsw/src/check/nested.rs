use std::collections::HashMap;

use oxc_ast::ast::{Function, Statement};
use oxc_span::GetSpan;

use crate::ir::Stmt;

use super::infer::Code;
use super::{C, Check, fail};

pub(crate) struct Order<'s> {
    at: Vec<(usize, &'s Function<'s>)>,
}

struct Placing<'s, 'a> {
    fns: HashMap<u32, &'s Function<'s>>,
    ends: &'a [(u32, u32)],
    needs: &'a HashMap<u32, Vec<u32>>,
    placed: HashMap<u32, usize>,
    open: Vec<u32>,
    out: Vec<(usize, &'s Function<'s>)>,
}

impl<'s> Placing<'s, '_> {
    fn place(&mut self, name: u32) -> C<usize> {
        if let Some(at) = self.placed.get(&name) {
            return Ok(*at);
        }
        let f = self.fns[&name];
        if self.open.contains(&name) {
            return fail(
                f.id.as_ref().map_or(f.span, |id| id.span),
                "no-recursive-local",
                "functions inside a function cannot call each other in a circle: make them top-level functions",
            );
        }
        self.open.push(name);
        let mut at = 0;
        for n in self.needs.get(&f.span.start).into_iter().flatten() {
            if *n == name {
                continue;
            }
            at = at.max(if self.fns.contains_key(n) {
                self.place(*n)?
            } else {
                let i = self.ends.iter().position(|(from, to)| from <= n && n < to);
                i.map_or(0, |i| i + 1)
            });
        }
        self.open.pop();
        self.placed.insert(name, at);
        self.out.push((at, f));
        Ok(at)
    }
}

impl<'s> Check<'s> {
    pub(crate) fn local_order(&mut self, ss: &'s [Statement<'s>]) -> Order<'s> {
        let mut names = vec![];
        let mut fns = HashMap::new();
        for s in ss {
            let Statement::FunctionDeclaration(f) = s else {
                continue;
            };
            if let Some(id) = &f.id {
                names.push(id.span.start);
                fns.insert(id.span.start, &**f);
            }
        }
        if names.is_empty() {
            return Order { at: vec![] };
        }
        let ends: Vec<(u32, u32)> = ss.iter().map(|s| (s.span().start, s.span().end)).collect();
        let sharing = self.sharing;
        let mut placing = Placing {
            fns,
            ends: &ends,
            needs: &sharing.needs,
            placed: HashMap::new(),
            open: vec![],
            out: vec![],
        };
        let mut failed = vec![];
        for n in names {
            placing.open.clear();
            if let Err(e) = placing.place(n) {
                failed.push((placing.fns[&n], e));
            }
        }
        let at = placing.out;
        for (f, e) in failed {
            self.told::<()>(Err(e));
            if let Some(id) = &f.id {
                self.no_name(id);
            }
        }
        Order { at }
    }

    pub(crate) fn define_locals(&mut self, order: &Order<'s>, at: usize, out: &mut Vec<Stmt>) {
        for (_, f) in order.at.iter().filter(|(i, _)| *i == at) {
            let Some(id) = &f.id else {
                continue;
            };
            let r = match f.body {
                Some(_) => self.define_local(id, Code::Fn(f), None, out),
                None => fail(f.span, "valid-syntax", "a function needs a body"),
            };
            if self.told(r).is_none() {
                self.no_name(id);
            }
        }
    }
}
