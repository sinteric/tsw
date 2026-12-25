use oxc_ast::ast::{
    BinaryExpression, BinaryOperator as B, Expression, StaticMemberExpression, StringLiteral,
};
use oxc_span::Span;

use crate::ir::{Expr, Kind};
use crate::known::Known;
use crate::syntax::{flexible, unparen};
use crate::types::Ty;

use super::chain::is_equal;
use super::cond::Test;
use super::expr::peel;
use super::flow::{Fact, Flow};
use super::{C, Check, fail};

pub(crate) struct Pair<'s> {
    pub(crate) left: &'s Expression<'s>,
    pub(crate) right: &'s Expression<'s>,
    pub(crate) op: B,
    pub(crate) by_case: bool,
    pub(crate) span: Span,
}

impl<'s> Pair<'s> {
    fn of(b: &'s BinaryExpression<'s>) -> Pair<'s> {
        Pair {
            left: &b.left,
            right: &b.right,
            op: b.operator,
            by_case: false,
            span: b.span,
        }
    }
}

fn kind_pair<'s>(
    b: &'s BinaryExpression<'s>,
) -> Option<(&'s StaticMemberExpression<'s>, &'s StringLiteral<'s>)> {
    match (unparen(&b.left), unparen(&b.right)) {
        (Expression::StaticMemberExpression(m), Expression::StringLiteral(s))
        | (Expression::StringLiteral(s), Expression::StaticMemberExpression(m))
            if m.property.name.as_str() == "kind" && !m.optional =>
        {
            Some((m, s))
        }
        _ => None,
    }
}

fn inner(t: &Ty) -> &Ty {
    match t {
        Ty::Null(t) => t,
        t => t,
    }
}

fn maybe(t: &Ty) -> bool {
    matches!(t, Ty::Null(_) | Ty::NullLit)
}

fn is_null(e: &Expression<'_>) -> bool {
    matches!(unparen(e), Expression::NullLiteral(_))
}

pub(crate) fn null_side<'s>(b: &'s BinaryExpression<'s>) -> Option<&'s Expression<'s>> {
    match (is_null(&b.left), is_null(&b.right)) {
        (false, false) => None,
        (true, _) => Some(&b.right),
        _ => Some(&b.left),
    }
}

impl<'s> Check<'s> {
    pub(crate) fn eq_test(&mut self, b: &'s BinaryExpression<'s>) -> C<Test> {
        super::chain::reject_op(b)?;
        if let Some((m, s)) = kind_pair(b) {
            return self.kind_test(b, m, s);
        }
        if let Some(side) = null_side(b) {
            return self.null_test(b, side);
        }
        let (l, r) = self.eq_sides(b)?;
        if *inner(&l.ty) == Ty::Dec || *inner(&r.ty) == Ty::Dec {
            return self.dec_op(b);
        }
        self.same_test(&Pair::of(b), l, r)
    }

    fn eq_sides(&mut self, b: &'s BinaryExpression<'s>) -> C<(Expr, Expr)> {
        let text = matches!(unparen(&b.left), Expression::StringLiteral(_));
        if text || flexible(self.src, &b.left) && !flexible(self.src, &b.right) {
            let r = self.expr(&b.right, None)?;
            let hint = (*inner(&r.ty) != Ty::Dec).then(|| r.ty.clone());
            let l = self.expr(&b.left, hint.as_ref())?;
            return Ok((l, r));
        }
        let l = self.expr(&b.left, None)?;
        let hint = (*inner(&l.ty) != Ty::Dec).then(|| l.ty.clone());
        let r = self.expr(&b.right, hint.as_ref())?;
        Ok((l, r))
    }

    fn null_test(&mut self, b: &'s BinaryExpression<'s>, side: &'s Expression<'s>) -> C<Test> {
        let now = self.expr(side, None)?;
        self.is_null_test(side, now, is_equal(b.operator), b.span)
    }

    pub(crate) fn is_null_test(
        &mut self,
        side: &'s Expression<'s>,
        now: Expr,
        equal: bool,
        span: Span,
    ) -> C<Test> {
        let whole = Fact::of(&now);
        let x = peel(now);
        if !matches!(x.ty, Ty::Null(_)) {
            return fail(
                span,
                "never-null",
                format!(
                    "{} is never null; this test is always the same",
                    self.name(&x.ty)
                ),
            );
        }
        let (mut null, mut some) = (self.fr().flow.clone(), self.fr().flow.clone());
        if let Some(p) = self.path_of(side)? {
            null.learn(&p, Fact::bare(Ty::NullLit));
            some.learn(&p, whole.not_null());
        }
        let x = Expr::new(Kind::IsNull(Box::new(x), equal), Ty::Bool, span);
        Ok(sided(x, equal, null, some))
    }

    fn common(&mut self, b: &Pair<'s>, l: &Expr, r: &Expr) -> C<Ty> {
        let (x, y) = (inner(&l.ty), inner(&r.ty));
        let ty = match (x, y) {
            (Ty::NullLit | Ty::Never, Ty::NullLit | Ty::Never) => Ty::Bool,
            (Ty::NullLit | Ty::Never, t) | (t, Ty::NullLit | Ty::Never) => t.clone(),
            (Ty::Lits(x), Ty::Lits(y)) => {
                let (x, y) = (*x, *y);
                self.both_lits(x, y)
            }
            (Ty::Lits(_), Ty::Str) => self.lits_or_text(x, r),
            (Ty::Str, Ty::Lits(_)) => self.lits_or_text(y, l),
            (Ty::Num(x), Ty::Num(y)) if x != y => return self.mixed_numbers(b.span, *x, *y),
            (x, y) if x == y => x.clone(),
            _ => {
                return fail(
                    b.span,
                    "comparable-values",
                    format!(
                        "cannot compare {} with {}",
                        self.name(&l.ty),
                        self.name(&r.ty)
                    ),
                );
            }
        };
        if !matches!(ty, Ty::Str | Ty::Num(_) | Ty::Bool | Ty::Lits(_)) {
            return fail(
                b.span,
                "comparable-values",
                format!("cannot compare {} with ===", self.name(&l.ty)),
            );
        }
        Ok(ty)
    }

    fn lits_or_text(&self, lits: &Ty, text: &Expr) -> Ty {
        match self.fits_lits(&Fact::of(text), &lits.clone().or_null()) {
            Some(_) => lits.clone(),
            None => Ty::Str,
        }
    }

    pub(crate) fn can_be_same(&self, span: Span, l: &Fact, r: &Fact) -> C<()> {
        let null = maybe(&l.ty) && maybe(&r.ty);
        if let (Some(x), Some(y)) = (self.values(l), self.values(r))
            && !null
            && !x.is_empty()
            && !y.is_empty()
            && !x.meets(&y)
        {
            return fail(
                span,
                "known-literal",
                format!(
                    "one side is {} here and the other {}, so this test is always the same",
                    x.shown(" or "),
                    y.shown(" or ")
                ),
            );
        }
        Ok(())
    }

    pub(crate) fn same_test(&mut self, b: &Pair<'s>, l: Expr, r: Expr) -> C<Test> {
        let ty = self.common(b, &l, &r)?;
        if !b.by_case {
            self.can_be_same(b.span, &Fact::of(&l), &Fact::of(&r))?;
        }
        let (fl, fr) = (Fact::there(&l), Fact::there(&r));
        let (mut same, mut other) = (self.fr().flow.clone(), self.fr().flow.clone());
        for (e, mine, theirs) in [(b.left, &fl, &fr), (b.right, &fr, &fl)] {
            if b.by_case && std::ptr::eq(e, b.right) {
                continue;
            }
            let Some(p) = self.path_of(e)? else {
                continue;
            };
            same.learn(&p, self.when_same(mine, theirs));
            if let Some(f) = self.when_other(mine, theirs) {
                other.learn(&p, f);
            }
        }
        let equal = is_equal(b.op);
        let ty = if maybe(&l.ty) || maybe(&r.ty) {
            ty.or_null()
        } else {
            ty
        };
        let (l, r) = (self.as_one(l, &ty), self.as_one(r, &ty));
        let op = if equal {
            B::StrictEquality
        } else {
            B::StrictInequality
        };
        let kind = Kind::Compare(op, Box::new(l), Box::new(r));
        let x = Expr::new(kind, Ty::Bool, b.span);
        Ok(sided(x, equal, same, other))
    }

    fn as_one(&self, x: Expr, ty: &Ty) -> Expr {
        let x = self.as_lits(x, Some(ty).filter(|t| t.plain_lits().is_some()));
        self.convert(x, ty)
    }

    fn when_same(&self, mine: &Fact, theirs: &Fact) -> Fact {
        if theirs.ty == Ty::Never {
            return mine.clone();
        }
        let base = if maybe(&theirs.ty) {
            mine.clone()
        } else {
            mine.clone().not_null()
        };
        let known = match (self.values(mine), self.values(theirs)) {
            (Some(a), Some(b)) => Some(a.only(|v| b.vals.contains(v))),
            (Some(a), None) => Some(a),
            (None, b) => b.map(|k| Known {
                fresh: k.fresh && !maybe(&mine.ty),
                ..k
            }),
        };
        let known = known.filter(|k| !self.every_value(&base.ty, k));
        match base.ty {
            Ty::Never | Ty::NullLit => base,
            ty => Fact::new(ty, known),
        }
    }

    fn when_other(&self, mine: &Fact, theirs: &Fact) -> Option<Fact> {
        let theirs_all = self.values(theirs)?;
        let [only] = &theirs_all.vals[..] else {
            return None;
        };
        if matches!(theirs.ty, Ty::Null(_)) {
            return None;
        }
        let known: Known = self.values(mine)?.only(|v| v != only);
        Some(Fact::new(mine.ty.clone(), Some(known)))
    }

    fn kind_test(
        &mut self,
        b: &'s BinaryExpression<'s>,
        m: &'s StaticMemberExpression<'s>,
        s: &'s StringLiteral<'s>,
    ) -> C<Test> {
        let on = self.object_of(m)?;
        let (Ty::Union(u, r) | Ty::Variant(u, _, r) | Ty::Cases(u, _, r)) = on.ty else {
            let l = self.member_of(on, m)?;
            let r = self.text_lit(s, Some(&l.ty))?;
            return self.same_test(&Pair::of(b), l, r);
        };
        let v = self.kind_index(u, s.value.as_str().unwrap_or(""), s.span)?;
        let cases = self.t.cases_of(&on.ty);
        if !cases.contains(&v) {
            return fail(
                b.span,
                "known-kind",
                format!(
                    "{} is never kind \"{}\", so this test is always the same",
                    self.name(&on.ty),
                    self.t.unions[u].variants[v].kind
                ),
            );
        }
        let rest: Vec<usize> = cases.into_iter().filter(|c| *c != v).collect();
        let (mut is, mut not) = (self.fr().flow.clone(), self.fr().flow.clone());
        if let Some(p) = self.path_of(&m.object)? {
            let mut sides = [Ty::Variant(u, v, r), self.t.of_cases(u, &rest, r)];
            if matches!(on.kind, Kind::NotNull(_)) {
                sides = sides.map(Ty::or_null);
            }
            let [a, b] = sides;
            is.learn(&p, Fact::bare(a));
            not.learn(&p, Fact::bare(b));
        }
        let equal = is_equal(b.operator);
        let x = Expr::new(Kind::HasTag(Box::new(on), v, equal), Ty::Bool, b.span);
        Ok(sided(x, equal, is, not))
    }
}

fn sided(x: Expr, equal: bool, same: Flow, other: Flow) -> Test {
    let (yes, no) = if equal { (same, other) } else { (other, same) };
    Test { x, yes, no }
}
