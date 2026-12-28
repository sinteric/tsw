use std::collections::HashSet;
use std::rc::Rc;

use oxc_ast::ast::TSType;
use oxc_span::{GetSpan, Span};

use crate::ir::FuncId;
use crate::types::{Ro, Ty};

use super::{C, Check};

pub(crate) type Parts = Rc<HashSet<Ty>>;
pub(crate) type Reading = Vec<(Span, Parts)>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Gives {
    Written,
    Parts(Parts),
    Deep,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Way {
    pub(crate) parts: bool,
    pub(crate) gives: Gives,
    pub(crate) ret: Ty,
}

#[derive(Clone)]
pub(crate) struct Ways {
    parts: Parts,
    left: Vec<Way>,
    fewest: Option<(usize, Span)>,
}

impl Ways {
    pub(crate) fn now(&self) -> &Way {
        self.left.last().expect("a way is left")
    }

    pub(crate) fn only_deep(&mut self) {
        let deep = self.left[0].ret.clone();
        self.left.retain(|w| w.ret == deep);
    }

    pub(crate) fn failed(&mut self, wrong: usize, first: Span) -> bool {
        if self.fewest.is_none_or(|(least, _)| wrong < least) {
            self.fewest = Some((wrong, first));
        }
        let more = self.left.len() > 1;
        if more {
            self.left.pop();
        }
        more
    }

    pub(crate) fn wrong_at(&self) -> Span {
        self.fewest.expect("every way has failed").1
    }

    pub(crate) fn reading(&self, body: Span) -> Option<(Span, Parts)> {
        self.now().parts.then(|| (body, Rc::clone(&self.parts)))
    }
}

fn whole(t: &Ty) -> Option<Ty> {
    match t {
        Ty::Struct(i, _) => Some(Ty::Struct(*i, Ro::Mut)),
        Ty::Union(u, _) | Ty::Cases(u, ..) => Some(Ty::Union(*u, Ro::Mut)),
        _ => None,
    }
}

impl<'s> Check<'s> {
    pub(crate) fn ways_to_read(&mut self, lent: &[&Ty], ret: &Ty, span: Span) -> C<Ways> {
        let mut parts = HashSet::new();
        for t in lent {
            self.parts_of(t, &mut parts);
        }
        let parts = Rc::new(parts);
        let held = self.with_parts_read(ret, &parts, span)?;
        let deep = ret.deep();
        let mut left: Vec<Way> = vec![];
        for (inside, gives, ret) in [
            (false, Gives::Written, ret),
            (true, Gives::Parts(Rc::clone(&parts)), &held),
            (false, Gives::Deep, &deep),
            (true, Gives::Deep, &deep),
        ] {
            let known = left.iter().any(|w| w.parts == inside && w.ret == *ret);
            if known || inside && parts.is_empty() {
                continue;
            }
            left.push(Way {
                parts: inside,
                gives,
                ret: ret.clone(),
            });
        }
        left.reverse();
        Ok(Ways {
            parts,
            left,
            fewest: None,
        })
    }

    pub(crate) fn parts_of(&self, t: &Ty, out: &mut HashSet<Ty>) {
        match t {
            Ty::Array(x, ..) | Ty::Null(x, _) => self.parts_of(x, out),
            Ty::Mix(all) => all.iter().for_each(|t| self.parts_of(t, out)),
            Ty::Struct(i, _) => {
                if let Some(own) = &self.t.structs[*i].own {
                    own.args.iter().for_each(|t| self.parts_of(t, out));
                } else if out.insert(Ty::Struct(*i, Ro::Mut)) {
                    let fields = self.t.fields(*i).iter();
                    fields.for_each(|(_, t)| self.parts_of(t, out));
                }
            }
            Ty::Union(u, _) | Ty::Cases(u, ..) if out.insert(Ty::Union(*u, Ro::Mut)) => {
                for v in &self.t.unions[*u].variants {
                    self.parts_of(&Ty::Struct(*v, Ro::Mut), out);
                }
            }
            _ => {}
        }
    }

    fn with_parts_read(&mut self, t: &Ty, parts: &Parts, span: Span) -> C<Ty> {
        Ok(match t {
            Ty::Array(x, seal, known) => {
                let x = self.with_parts_read(x, parts, span)?;
                Ty::Array(Box::new(x), *seal, known.clone())
            }
            Ty::Null(x, nil) => {
                let x = self.with_parts_read(x, parts, span)?;
                Ty::Null(Box::new(x), *nil)
            }
            Ty::Mix(all) => {
                let all = all.iter().map(|t| self.with_parts_read(t, parts, span));
                Ty::Mix(all.collect::<C<_>>()?)
            }
            t => match whole(t) {
                Some(w) if parts.contains(&w) => t.deep(),
                Some(w) => self.with_arguments_read(t, &w, parts, span)?,
                None => t.clone(),
            },
        })
    }

    fn with_arguments_read(&mut self, t: &Ty, whole: &Ty, parts: &Parts, span: Span) -> C<Ty> {
        let Some((name, args)) = self.inst_args.get(whole).cloned() else {
            return Ok(t.clone());
        };
        let mut read = vec![];
        for a in &args {
            read.push(self.with_parts_read(a, parts, span)?);
        }
        if read == args {
            return Ok(t.clone());
        }
        let made = self.inst_type(name, read, span)?;
        Ok(if t.readonly() { made.deep() } else { made })
    }

    pub(crate) fn lent_result(&self, gives: &Gives, ret: Ty) -> Ty {
        match gives {
            Gives::Written => ret,
            Gives::Parts(parts) => self.with_same_parts(&ret, parts),
            Gives::Deep => ret.deep(),
        }
    }

    fn with_same_parts(&self, t: &Ty, parts: &Parts) -> Ty {
        match t {
            Ty::Array(x, seal, known) => Ty::Array(
                Box::new(self.with_same_parts(x, parts)),
                *seal,
                known.clone(),
            ),
            Ty::Null(x, nil) => Ty::Null(Box::new(self.with_same_parts(x, parts)), *nil),
            Ty::Mix(all) => Ty::Mix(all.iter().map(|t| self.with_same_parts(t, parts)).collect()),
            Ty::Struct(i, _) if self.t.structs[*i].own.is_some() && self.holds_parts(t, parts) => {
                Ty::Struct(*i, Ro::Parts)
            }
            t if self.holds_parts(t, parts) => t.deep(),
            t => t.clone(),
        }
    }

    pub(crate) fn holds_parts(&self, t: &Ty, parts: &HashSet<Ty>) -> bool {
        match t {
            Ty::Array(x, ..) | Ty::Null(x, _) => self.holds_parts(x, parts),
            Ty::Mix(all) => all.iter().any(|t| self.holds_parts(t, parts)),
            t => whole(t).is_some_and(|w| {
                let args = self
                    .inst_args
                    .get(&w)
                    .into_iter()
                    .flat_map(|(_, args)| args);
                parts.contains(&w) || args.into_iter().any(|t| self.holds_parts(t, parts))
            }),
        }
    }

    pub(crate) fn resolve(&mut self, t: &'s TSType<'s>) -> C<Ty> {
        let at = t.span();
        let mut around = self.readers.reading.iter();
        let inside = around.find(|(body, _)| body.contains_inclusive(at));
        let Some(parts) = inside.map(|(_, parts)| Rc::clone(parts)) else {
            return self.resolve_written(t);
        };
        let reading = std::mem::take(&mut self.readers.reading);
        let written = self.resolve_written(t);
        self.readers.reading = reading;
        let written = written?;
        if whole(&written).is_some_and(|w| parts.contains(&w)) {
            return Ok(written.deep());
        }
        let got = self.resolve_written(t)?;
        self.with_parts_read(&got, &parts, at)
    }

    pub(crate) fn reading_of(&self, func: FuncId, body: Option<Span>) -> Reading {
        let ways = self.readers.ways_of(func);
        let reading = ways.zip(body).and_then(|(w, body)| w.reading(body));
        reading.into_iter().collect()
    }
}
