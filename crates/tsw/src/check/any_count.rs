use oxc_ast::ast::{BinaryOperator as B, CallExpression, FormalParameter, FormalParameterRest};
use oxc_span::{GetSpan, Span};

use super::flow::Fact;
use super::infer::Code;
use super::rest::Args;
use super::{C, Check, Defaults, Fill, fail};
use crate::ir::{Expr, Kind, Lib, Piece, Target};
use crate::types::{FnSig, Nil, Ty};

impl FnSig {
    pub(crate) fn fixed(&self) -> &[Ty] {
        &self.params[..self.params.len() - usize::from(self.rest)]
    }

    pub(crate) fn any_more(&self) -> Option<Ty> {
        let list = self.params.last().filter(|_| self.rest)?;
        Some(Fact::element(list).ty)
    }

    fn given_at(&self, i: usize) -> Option<Ty> {
        self.fixed().get(i).cloned().or_else(|| self.any_more())
    }

    fn same_form(&self, o: &FnSig) -> bool {
        !self.rest && !o.rest || self.rest == o.rest && self.params.len() == o.params.len()
    }

    pub(crate) fn fills<'s>(&self) -> Option<Defaults<'s>> {
        let must = self.fixed().iter().map(|_| Fill::Must);
        let all = must.chain([Fill::Rest]);
        self.rest.then(|| all.collect())
    }

    pub(crate) fn given_to(&self, own: &FnSig) -> Vec<Ty> {
        if self.same_form(own) {
            return self.params.clone();
        }
        let fixed = own.fixed().len();
        let mut out: Vec<Ty> = (0..fixed).map_while(|i| self.given_at(i)).collect();
        out.extend(own.params[out.len()..].iter().cloned());
        out
    }
}

impl<'s> Check<'s> {
    pub(crate) fn any_count_of(&self, code: Code<'s>, want: &FnSig) -> C<FnSig> {
        let ps = code.params();
        let (items, fixed) = (ps.items.len(), want.fixed().len());
        if !want.rest && ps.rest.is_none() {
            return Ok(want.clone());
        }
        let all = match ps.rest {
            None => items.max(fixed),
            Some(_) => items,
        };
        let given: Option<Vec<Ty>> = (0..all).map(|i| want.given_at(i)).collect();
        let Some(mut params) = given else {
            return fail(
                ps.span,
                "argument-count",
                format!("this function is given {fixed} argument(s)"),
            );
        };
        for (i, p) in ps.items.iter().enumerate().skip(fixed) {
            match Fill::of(p) {
                Fill::Must => return self.may_get_none(p, i, want),
                Fill::Missing => {
                    let name = self.text(p.pattern.span());
                    params[i] = self.left_out(params[i].clone(), name, p.span)?;
                }
                _ => {}
            }
        }
        params.push(match &ps.rest {
            Some(r) => self.left_over(want, items, r.span)?,
            None => want.params[fixed].clone(),
        });
        Ok(FnSig {
            params,
            rest: true,
            ..want.clone()
        })
    }

    pub(crate) fn names_more(&self, code: Code<'s>, k: usize) -> bool {
        let want = &self.t.fns[k];
        want.rest && code.params().items.len() > want.fixed().len()
    }

    pub(crate) fn called_by_type(
        &mut self,
        target: Target,
        c: &'s CallExpression<'s>,
        args: &Args<'s>,
    ) -> C<Option<Expr>> {
        let k = match target {
            Target::Func(f) => self.fills.typed.get(&f).copied(),
            Target::Host(_) => None,
        };
        match k {
            Some(k) if args.counted().is_err() => self.fn_value(&c.callee, k),
            _ => Ok(None),
        }
    }

    fn left_over(&self, want: &FnSig, from: usize, span: Span) -> C<Ty> {
        let more = want.any_more();
        let mut left = want.fixed().iter().skip(from).chain(&more);
        let list = want.params.last().filter(|_| want.rest);
        let Some(first) = left.next() else {
            return fail(
                span,
                "rest-parameters",
                "nothing is left for the `...rest` of this function: leave it out",
            );
        };
        if !left.all(|t| t == first) {
            return fail(
                span,
                "rest-parameters",
                "the values left for this `...rest` have several types: name each parameter",
            );
        }
        Ok(list.cloned().unwrap_or_else(|| Ty::arr(first.clone())))
    }

    fn may_get_none<T>(&self, p: &FormalParameter<'s>, i: usize, want: &FnSig) -> C<T> {
        let least = match want.fixed().len() {
            0 => "with no value at all".to_owned(),
            n => format!("with only {n} value(s)"),
        };
        let shown = self.text(p.span);
        let name = p.pattern.get_binding_identifier().map(|b| b.name.as_str());
        let msg = if name.is_some_and(|n| shown.starts_with(n)) {
            format!(
                "this function may be called {least}, so its parameter {} may get none: give it a default, `{shown} = ...`, or take a list, `...{}`",
                i + 1,
                name.unwrap_or(shown)
            )
        } else {
            let to = name.map_or("write a default for this part".to_owned(), |_| {
                format!("give an arrow function with a default, `(x = 0) => {shown}(x)`")
            });
            format!("`{shown}` may be called {least} here, and it needs one: {to}")
        };
        fail(p.span, "rest-parameters", msg)
    }

    pub(crate) fn may_lack(
        &self,
        name: &str,
        (own, want): (&FnSig, &FnSig),
        fills: Option<&Defaults<'s>>,
    ) -> String {
        let must = |i: usize| fills.is_none_or(|f| matches!(f[i], Fill::Must));
        let lacks = (want.fixed().len()..own.fixed().len()).any(must);
        if !want.rest || !lacks {
            return String::new();
        }
        format!(
            ": it may be called with {} value(s) here, and `{name}` needs {}: give an arrow function with a default, like `(x = 0) => {name}(x)`",
            want.fixed().len(),
            own.fixed().len()
        )
    }

    pub(crate) fn own_rest(&mut self, r: &'s FormalParameterRest<'s>, given: &Ty) -> C<Ty> {
        let own = self.rest_type(r)?;
        let (given, el) = (Fact::element(given).ty, Fact::element(&own).ty);
        if self.t.passed_as(&given, &el) {
            return Ok(own);
        }
        fail(
            r.span,
            "type-mismatch",
            format!(
                "this parameter gets values of type {}, written as a list of {}",
                self.name(&given),
                self.name(&el)
            ),
        )
    }

    pub(crate) fn takes_any(
        &self,
        own: &FnSig,
        want: &FnSig,
        fills: Option<&Defaults<'s>>,
    ) -> bool {
        let fixed = own.fixed();
        let filled = |i: usize| fills.is_some_and(|f| !matches!(f[i], Fill::Must));
        let each = fixed.iter().enumerate().all(|(i, t)| {
            let given = want.given_at(i);
            let sure = i < want.fixed().len() || filled(i);
            sure && given.is_none_or(|g| self.t.passed_as(&g, t))
        });
        let more = want.any_more();
        let mut left = want.fixed().iter().skip(fixed.len()).chain(&more);
        let left = own
            .any_more()
            .is_none_or(|el| left.all(|g| self.t.passed_as(g, &el)));
        each && left
    }

    pub(crate) fn any_count_args(
        &mut self,
        (own, want): (&FnSig, &FnSig),
        fills: Option<&Defaults<'s>>,
        span: Span,
    ) -> C<Vec<Expr>> {
        let (named, given) = (own.fixed().len(), want.fixed().len());
        let param = |i: usize| Expr::new(Kind::Local(i), want.params[i].clone(), span);
        let mut out = vec![];
        for (i, t) in own.fixed().iter().enumerate() {
            let fill = fills.map_or(Fill::Must, |f| f[i]);
            out.push(match (i < given, want.any_more()) {
                (true, _) => self.convert(param(i), t),
                (false, Some(el)) => {
                    let or = self.filled(fill, t, span)?;
                    self.listed_or((param(given), given, i - given), (&el, t), or)
                }
                (false, None) => self.filled(fill, t, span)?,
            });
        }
        let Some(el) = own.any_more() else {
            return Ok(out);
        };
        let list = own.params.last().expect("it takes a list").clone();
        let mut pieces = vec![];
        for i in named..given {
            pieces.push(Piece::One(self.convert(param(i), &el)));
        }
        if want.rest {
            let skip = named.saturating_sub(given);
            let xs = left_from(param(given), skip);
            let xs = self.elements_as(xs, &el);
            if pieces.is_empty() && skip > 0 {
                out.push(Expr { ty: list, ..xs });
                return Ok(out);
            }
            pieces.push(Piece::Spread(xs));
        }
        out.push(Expr::new(Kind::Array(pieces), list, span));
        Ok(out)
    }

    fn listed_or(
        &self,
        (list, param, at): (Expr, usize, usize),
        (el, want): (&Ty, &Ty),
        or: Expr,
    ) -> Expr {
        let span = list.span;
        let whole = |v: usize| Expr::new(Kind::Int(v as i128), Ty::I64, span);
        let again = Expr::new(Kind::Local(param), list.ty.clone(), span);
        let count = Expr::new(Kind::Lib(Lib::Length, vec![again]), Ty::I64, span);
        let more = Kind::Compare(B::GreaterThan, Box::new(count), Box::new(whole(at)));
        let more = Expr::new(more, Ty::Bool, span);
        let index = Kind::Index(Box::new(list), Box::new(whole(at)));
        let one = match el {
            Ty::Null(..) => Expr::new(index, el.clone(), span),
            _ => {
                let maybe = Ty::Null(Box::new(el.clone()), Nil::Null);
                let one = Expr::new(index, maybe, span);
                Expr::new(Kind::NotNull(Box::new(one)), el.clone(), span)
            }
        };
        let one = self.convert(one, want);
        Expr::new(Kind::Pick(Box::new([more, one, or])), want.clone(), span)
    }
}

fn left_from(list: Expr, skip: usize) -> Expr {
    if skip == 0 {
        return list;
    }
    let (ty, span) = (list.ty.clone(), list.span);
    let skip = Expr::new(Kind::Int(skip as i128), Ty::I64, span);
    Expr::new(Kind::Lib(Lib::Slice, vec![list, skip]), ty, span)
}
