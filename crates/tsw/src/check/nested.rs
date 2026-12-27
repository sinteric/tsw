use std::collections::HashMap;

use oxc_ast::ast::{BindingIdentifier, Function, Statement};
use oxc_span::GetSpan;

use crate::ir::Stmt;

use super::infer::Code;
use super::{C, Check, Name, fail};

pub(crate) struct Order<'s> {
    at: Vec<(usize, &'s Function<'s>)>,
}

struct Placing<'s, 'a> {
    fns: HashMap<u32, &'s Function<'s>>,
    ends: &'a [(u32, u32)],
    needs: &'a HashMap<u32, Vec<u32>>,
    uses: &'a HashMap<u32, Vec<u32>>,
    first: HashMap<u32, usize>,
    placed: HashMap<u32, usize>,
    open: Vec<u32>,
    out: Vec<(usize, &'s Function<'s>)>,
}

impl<'s> Placing<'s, '_> {
    fn statement(&self, at: u32) -> Option<usize> {
        let i = self.ends.partition_point(|(_, to)| *to <= at);
        (i < self.ends.len() && self.ends[i].0 <= at).then_some(i)
    }

    fn first_use(&mut self, name: u32) -> usize {
        if let Some(at) = self.first.get(&name) {
            return *at;
        }
        let f = self.fns[&name];
        let own = self.statement(name).expect("it is one of the statements");
        self.first.insert(name, own);
        let mut first = None;
        for at in self.uses.get(&f.span.start).into_iter().flatten() {
            let Some(i) = self.statement(*at) else {
                continue;
            };
            let user = self.fns.values().find(|g| g.span.start == self.ends[i].0);
            let user = user.and_then(|g| g.id.as_ref()).map(|id| id.span.start);
            let i = match user {
                Some(n) if n == name => continue,
                Some(n) => self.first_use(n),
                None => i,
            };
            first = Some(first.map_or(i, |f: usize| f.min(i)));
        }
        let first = first.unwrap_or(own);
        self.first.insert(name, first);
        first
    }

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
        let mut at = self.first_use(name);
        for n in self.needs.get(&f.span.start).into_iter().flatten() {
            if *n == name {
                continue;
            }
            at = at.max(if self.fns.contains_key(n) {
                self.place(*n)?
            } else {
                self.statement(*n).map_or(0, |i| i + 1)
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
            uses: &sharing.uses,
            first: HashMap::new(),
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
                Some(_) => self.define_hoisted(id, f, out),
                None => fail(f.span, "valid-syntax", "a function needs a body"),
            };
            if self.told(r).is_none() {
                self.no_name(id);
            }
        }
    }
    fn define_hoisted(
        &mut self,
        id: &'s BindingIdentifier<'s>,
        f: &'s Function<'s>,
        out: &mut Vec<Stmt>,
    ) -> C<()> {
        let fr = self.f();
        let set = fr.names.values().filter_map(|n| match n {
            Name::Var(v) if v.last > 0 => Some(v.id),
            _ => None,
        });
        let anywhere = fr.flow.with_values(set);
        let flow = std::mem::replace(&mut fr.flow, anywhere);
        let made = self.define_local(id, Code::Fn(f), None, out);
        self.f().flow = flow;
        made
    }
}
