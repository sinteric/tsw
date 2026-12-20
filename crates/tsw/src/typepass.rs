use std::collections::HashMap;

use oxc_ast::ast::Expression;
use oxc_span::{GetSpan, Span};

use crate::cx::Cx;
use crate::handlers::FnTy;
use crate::types::{Num, Ro, Ty};
use crate::{R, err};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Pass {
    #[default]
    Outside,
    Check,
    Emit,
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum Canon<'s> {
    Base(Ty),
    Struct(&'s str, Vec<Canon<'s>>, Ro),
    Union(&'s str, Vec<Canon<'s>>, Ro),
    Variant(&'s str, Vec<Canon<'s>>, usize, Ro),
    Res(&'s str, Vec<Canon<'s>>),
    Array(Box<Canon<'s>>, bool),
    Null(Box<Canon<'s>>),
    Fn(Vec<Canon<'s>>, Box<Canon<'s>>, bool),
    Lits(Vec<String>),
    Unnamed(Ty),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
    Probe,
    Reduce,
}

type Key = (usize, usize, usize, Kind);

#[derive(Clone, Default)]
pub(crate) struct TypePass<'s> {
    pass: Pass,
    base: [usize; 4],
    frames: HashMap<(usize, usize, Vec<Canon<'s>>), usize>,
    at: usize,
    table: HashMap<Key, Canon<'s>>,
    walks: HashMap<(usize, usize, usize, Option<Ty>), Ty>,
    skipped: bool,
}

fn node(e: &Expression<'_>) -> usize {
    std::ptr::from_ref(e) as usize
}

fn repeats(e: &Expression<'_>) -> bool {
    matches!(
        e,
        Expression::CallExpression(_)
            | Expression::ConditionalExpression(_)
            | Expression::ArrayExpression(_)
    )
}

impl<'s> Cx<'s> {
    pub(crate) fn unit<T>(&mut self, f: impl Fn(&mut Self) -> R<T>) -> R<T> {
        if self.tp.pass != Pass::Outside {
            return f(self);
        }
        let base = [
            self.structs.len(),
            self.unions.len(),
            self.resources.len(),
            self.fn_types.len(),
        ];
        let sites = self.sites.borrow().len();
        let mut check = self.clone();
        check.tp = TypePass {
            pass: Pass::Check,
            base,
            ..TypePass::default()
        };
        let r = f(&mut check)?;
        if check.tp.table.is_empty() && !check.tp.skipped {
            *self = check;
            self.tp = TypePass::default();
            return Ok(r);
        }
        let TypePass { frames, table, .. } = std::mem::take(&mut check.tp);
        drop(check);
        self.sites.borrow_mut().truncate(sites);
        self.tp = TypePass {
            pass: Pass::Emit,
            base,
            frames,
            table,
            ..TypePass::default()
        };
        let r = f(self);
        self.tp = TypePass::default();
        r
    }

    pub(crate) fn in_frame<T>(
        &mut self,
        f: usize,
        given: &[Ty],
        body: impl FnOnce(&mut Self) -> R<T>,
    ) -> R<T> {
        if self.tp.pass == Pass::Outside {
            return body(self);
        }
        let key = (self.tp.at, f, given.iter().map(|t| self.canon(t)).collect());
        let next = self.tp.frames.len() + 1;
        let id = *self.tp.frames.entry(key).or_insert(next);
        let outer = std::mem::replace(&mut self.tp.at, id);
        let r = body(self);
        self.tp.at = outer;
        r
    }

    pub(crate) fn walked(&mut self, e: &Expression<'_>, exp: Option<&Ty>) -> Option<Ty> {
        if self.tp.pass != Pass::Check || !repeats(e) {
            return None;
        }
        let key = (self.tp.at, node(e), self.scopes.len(), exp.cloned());
        let t = self.tp.walks.get(&key).cloned()?;
        self.tp.skipped = true;
        Some(t)
    }

    pub(crate) fn note_num(&mut self, span: Span, t: &Ty) {
        if self.probing == 0
            && let Ty::Num(n) = t
            && *n != Num::I64
        {
            self.numbers.insert((span.start, span.end), *n);
        }
    }

    pub(crate) fn walk_done(&mut self, e: &Expression<'_>, exp: Option<&Ty>, t: &Ty) {
        if self.tp.pass == Pass::Check && repeats(e) {
            let key = (self.tp.at, node(e), self.scopes.len(), exp.cloned());
            self.tp.walks.insert(key, t.clone());
        }
    }

    fn key(&self, e: &Expression<'_>, kind: Kind) -> Key {
        (self.tp.at, node(e), self.scopes.len(), kind)
    }

    fn recorded(&mut self, e: &'s Expression<'s>, kind: Kind) -> R<Option<Ty>> {
        let Some(c) = self.tp.table.get(&self.key(e, kind)).cloned() else {
            return match self.tp.pass {
                Pass::Check => Ok(None),
                _ => err(
                    e.span(),
                    "internal: the type pass did not record this expression",
                ),
            };
        };
        self.uncanon(&c, e.span()).map(Some)
    }

    fn record(&mut self, e: &Expression<'_>, kind: Kind, t: &Ty) {
        let c = self.canon(t);
        self.tp.table.insert(self.key(e, kind), c);
    }

    pub(crate) fn expr_type_of_code(&mut self, e: &'s Expression<'s>) -> R<Ty> {
        if let Some(t) = self.recorded(e, Kind::Probe)? {
            return Ok(t);
        }
        let saved = std::mem::take(&mut self.code);
        let saved_locals = self.locals.len();
        let made = (self.lifts.len(), self.env_ptrs.len(), self.jobs.len());
        self.probing += 1;
        let r = self.expr(e, None);
        self.probing -= 1;
        self.code = saved;
        self.drop_locals(saved_locals);
        if self.jobs.len() == made.2 {
            self.lifts.truncate(made.0);
            self.env_ptrs.truncate(made.1);
        }
        let t = r?;
        self.record(e, Kind::Probe, &t);
        Ok(t)
    }

    pub(crate) fn decided(
        &mut self,
        e: &'s Expression<'s>,
        first: &Ty,
        then: &Ty,
        attempt: impl Fn(&mut Self, &Ty) -> R<Ty>,
    ) -> R<Ty> {
        if let Some(t) = self.recorded(e, Kind::Reduce)? {
            return attempt(self, &t);
        }
        let snap = self.snapshot();
        match attempt(self, first) {
            Ok(t) => {
                self.record(e, Kind::Reduce, first);
                Ok(t)
            }
            Err(failed) => {
                self.restore(snap);
                self.record(e, Kind::Reduce, then);
                attempt(self, then).map_err(|_| failed)
            }
        }
    }

    pub(crate) fn snapshot(&self) -> (Self, usize) {
        (self.clone(), self.sites.borrow().len())
    }

    pub(crate) fn restore(&mut self, (snap, sites): (Self, usize)) {
        *self = snap;
        self.sites.borrow_mut().truncate(sites);
    }

    pub(crate) fn fn_index(&mut self, ft: FnTy) -> usize {
        match self.fn_types.iter().position(|x| *x == ft) {
            Some(k) => k,
            None => {
                self.fn_types.push(ft);
                self.fn_types.len() - 1
            }
        }
    }

    fn named(&self, t: Ty) -> Option<(&'s str, Vec<Canon<'s>>)> {
        let (n, args) = self.inst_args.get(&t)?;
        Some((n, args.iter().map(|a| self.canon(a)).collect()))
    }

    fn canon(&self, t: &Ty) -> Canon<'s> {
        let [st, un, rs, fts] = self.tp.base;
        let made = match t {
            Ty::Struct(i, ro) if *i >= st => self
                .named(Ty::Struct(*i, Ro::Mut))
                .map(|(n, a)| Canon::Struct(n, a, *ro)),
            Ty::Union(i, ro) if *i >= un => self
                .named(Ty::Union(*i, Ro::Mut))
                .map(|(n, a)| Canon::Union(n, a, *ro)),
            Ty::Variant(i, v, ro) if *i >= un => self
                .named(Ty::Union(*i, Ro::Mut))
                .map(|(n, a)| Canon::Variant(n, a, *v, *ro)),
            Ty::Res(i) if *i >= rs => self.named(Ty::Res(*i)).map(|(n, a)| Canon::Res(n, a)),
            Ty::Fn(k) if *k >= fts => {
                let f = &self.fn_types[*k];
                Some(Canon::Fn(
                    f.params.iter().map(|p| self.canon(p)).collect(),
                    Box::new(self.canon(&f.ret)),
                    f.asy,
                ))
            }
            Ty::Array(e, m) => Some(Canon::Array(Box::new(self.canon(e)), *m)),
            Ty::Null(e) => Some(Canon::Null(Box::new(self.canon(e)))),
            Ty::Lits(i) => Some(Canon::Lits(self.lits[*i].members.clone())),
            t => return Canon::Base(t.clone()),
        };
        made.unwrap_or_else(|| Canon::Unnamed(t.clone()))
    }

    fn uncanon(&mut self, c: &Canon<'s>, span: Span) -> R<Ty> {
        let inst = |s: &mut Self, n: &'s str, a: &[Canon<'s>]| -> R<Ty> {
            let mut args = vec![];
            for x in a {
                args.push(s.uncanon(x, span)?);
            }
            s.inst_type(n, args, span)
        };
        Ok(match c {
            Canon::Base(t) => t.clone(),
            Canon::Struct(n, a, ro) => match inst(self, n, a)? {
                Ty::Struct(i, _) => Ty::Struct(i, *ro),
                t => t,
            },
            Canon::Union(n, a, ro) => match inst(self, n, a)? {
                Ty::Union(i, _) => Ty::Union(i, *ro),
                t => t,
            },
            Canon::Variant(n, a, v, ro) => match inst(self, n, a)? {
                Ty::Union(i, _) => Ty::Variant(i, *v, *ro),
                t => t,
            },
            Canon::Res(n, a) => inst(self, n, a)?,
            Canon::Array(e, m) => Ty::Array(Box::new(self.uncanon(e, span)?), *m),
            Canon::Null(e) => Ty::Null(Box::new(self.uncanon(e, span)?)),
            Canon::Lits(members) => Ty::Lits(self.lit_set(members.clone())),
            Canon::Fn(ps, r, asy) => {
                let mut params = vec![];
                for p in ps {
                    params.push(self.uncanon(p, span)?);
                }
                let ret = self.uncanon(r, span)?;
                Ty::Fn(self.fn_index(FnTy {
                    params,
                    ret,
                    asy: *asy,
                }))
            }
            Canon::Unnamed(t) => {
                if self.tp.pass == Pass::Check {
                    t.clone()
                } else {
                    return err(span, "internal: the type pass made a type without a name");
                }
            }
        })
    }
}
