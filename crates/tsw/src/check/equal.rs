use oxc_ast::ast::{BinaryExpression, BinaryOperator as B, Expression};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind};
use crate::known::Known;
use crate::syntax::{flexible, unparen};
use crate::types::{Nil, Ty};

use super::chain::{is_equal, is_strict};
use super::cond::Test;
use super::expr::peel;
use super::flow::{Fact, Flow, Owner, Path, owner};
use super::regex::PATTERN;
use super::unknown::holds_original;
use super::widen::mixed;
use super::{C, Check, fail, fail_fix};

pub(crate) const MISSING: &str = "missing-is-not-null";

const NEW: &str = "new-is-never-the-same";

pub(crate) fn made_here(e: &Expression<'_>) -> Option<&'static str> {
    Some(match unparen(e) {
        Expression::ObjectExpression(_) | Expression::NewExpression(_) => "object",
        Expression::ArrayExpression(_) => "list",
        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => "function",
        _ => return None,
    })
}

pub(crate) struct Pair<'s> {
    pub(crate) left: &'s Expression<'s>,
    pub(crate) right: &'s Expression<'s>,
    pub(crate) op: B,
    pub(crate) by_case: bool,
    pub(crate) owner: Option<Owner>,
    pub(crate) span: Span,
}

impl<'s> Pair<'s> {
    fn of(b: &'s BinaryExpression<'s>) -> Pair<'s> {
        Pair {
            left: &b.left,
            right: &b.right,
            op: b.operator,
            by_case: false,
            owner: None,
            span: b.span,
        }
    }
}

fn maybe(t: &Ty) -> bool {
    t.nil().is_some()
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

pub(crate) fn is_undefined(e: &Expression<'_>) -> bool {
    matches!(unparen(e), Expression::Identifier(id) if id.name == "undefined")
}

fn undefined_test<T>(b: &BinaryExpression<'_>) -> C<T> {
    let op = if is_equal(b.operator) { "==" } else { "!=" };
    let (l, r) = (b.left.span(), b.right.span());
    let (span, text) = if is_undefined(&b.right) {
        (Span::new(l.end, r.end), format!(" {op} null"))
    } else {
        (Span::new(l.start, r.start), format!("null {op} "))
    };
    fail_fix(
        b.span,
        "no-undefined",
        format!("`undefined` is not written here: `{op} null` finds a value that is missing"),
        Some((span, text)),
    )
}

impl<'s> Check<'s> {
    pub(crate) fn eq_test(&mut self, b: &'s BinaryExpression<'s>) -> C<Test> {
        if is_undefined(&b.left) || is_undefined(&b.right) {
            return undefined_test(b);
        }
        self.nan_test(b)?;
        [&b.left, &b.right]
            .into_iter()
            .try_for_each(|e| self.not_new(e, b.span))?;
        super::chain::reject_op(b)?;
        if let Some(t) = self.typeof_test(b)? {
            return Ok(t);
        }
        if let Some(side) = null_side(b) {
            return self.null_test(b, side);
        }
        let (l, r) = self.eq_sides(b)?;
        if *l.ty.there() == Ty::Dec || *r.ty.there() == Ty::Dec {
            return self.dec_op(b);
        }
        self.same_test(&Pair::of(b), l, r)
    }

    pub(crate) fn not_new(&self, e: &Expression<'s>, span: Span) -> C<()> {
        let Some(what) = made_here(e) else {
            return Ok(());
        };
        let text = self.text(e.span());
        let instead = match unparen(e) {
            Expression::ArrayExpression(xs) if xs.elements.is_empty() => {
                "ask for its length, `xs.length === 0`"
            }
            Expression::ArrayExpression(_) => "compare the lengths and the elements",
            Expression::ObjectExpression(_) => "compare the fields, `a.x === b.x`",
            _ => "hold it in a `const` first and compare with that",
        };
        fail(
            span,
            NEW,
            format!("`{text}` makes a new {what}, which is the same as no other one: {instead}"),
        )
    }

    fn eq_sides(&mut self, b: &'s BinaryExpression<'s>) -> C<(Expr, Expr)> {
        let text = matches!(unparen(&b.left), Expression::StringLiteral(_));
        if text || flexible(self.src, &b.left) && !flexible(self.src, &b.right) {
            let r = self.expr(&b.right, None)?;
            let hint = (*r.ty.there() != Ty::Dec).then(|| r.ty.clone());
            let hint = hint.filter(|t| self.may_be_text(t, &b.left));
            let l = self.expr(&b.left, hint.as_ref())?;
            return Ok((l, r));
        }
        let l = self.expr(&b.left, None)?;
        let hint = (*l.ty.there() != Ty::Dec).then(|| l.ty.clone());
        let hint = hint.filter(|t| self.may_be_text(t, &b.right));
        let r = self.expr(&b.right, hint.as_ref())?;
        Ok((l, r))
    }

    fn may_be_text(&self, t: &Ty, e: &'s Expression<'s>) -> bool {
        let Ty::Lits(set) = t.there() else {
            return true;
        };
        let all: Vec<usize> = (0..self.t.lits[*set].members.len()).collect();
        !self.in_instance() || self.is_member((*set, &all), e)
    }

    fn null_test(&mut self, b: &'s BinaryExpression<'s>, side: &'s Expression<'s>) -> C<Test> {
        let now = self.expr(side, None)?;
        if is_strict(b.operator) && now.ty.may_be_missing() {
            let op = if is_equal(b.operator) { "==" } else { "!=" };
            let (l, r) = (b.left.span(), b.right.span());
            let fix = Some((Span::new(l.end, r.start), format!(" {op} ")));
            return fail_fix(
                b.span,
                MISSING,
                format!(
                    "{} is `undefined` when it is missing, not `null`: write `{op} null`, which finds both",
                    self.name(&now.ty)
                ),
                fix,
            );
        }
        let own = now.ty.clone();
        let equal = is_equal(b.operator);
        let mut test = self.is_null_test(side, now, equal, b.span)?;
        if is_strict(b.operator)
            && self.t.any_type(&own)
            && own.nil().is_none()
            && let Some(p) = self.path_of(side)?
        {
            let there = if equal { &mut test.no } else { &mut test.yes };
            there.learn(&p, Fact::bare(own));
        }
        Ok(test)
    }

    pub(crate) fn is_null_test(
        &mut self,
        side: &'s Expression<'s>,
        now: Expr,
        equal: bool,
        span: Span,
    ) -> C<Test> {
        let path = self.path_of(side)?;
        self.null_at(path.as_ref(), Some(side), now, equal, span)
    }

    pub(crate) fn null_at(
        &self,
        path: Option<&Path<'s>>,
        side: Option<&'s Expression<'s>>,
        now: Expr,
        equal: bool,
        span: Span,
    ) -> C<Test> {
        let there = now.ty.nil().is_some();
        let now = self.holding(now);
        let whole = Fact::of(&now);
        let x = peel(now);
        if !matches!(x.ty, Ty::Null(..)) {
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
        if let Some(side) = side {
            self.learn_chain(&mut some, side);
        }
        if let Some(p) = path {
            if side.and_then(|e| self.cut_chain(e)).is_none() {
                let none = match x.ty.nil() {
                    _ if !there => self.nothing_of(&whole.ty),
                    Some(Nil::Null) => Ty::NullLit,
                    _ => whole.ty.clone(),
                };
                self.end_at_never(&mut null, &none);
                null.learn(p, Fact::bare(none));
            }
            some.learn(p, whole.not_null());
        }
        let x = Expr::new(Kind::IsNull(Box::new(x), equal), Ty::Bool, span);
        Ok(sided(x, equal, null, some))
    }

    fn same_nothing(&self, b: &Pair<'s>, l: &Ty, r: &Ty) -> C<()> {
        let (Some(x), Some(y)) = (l.nil(), r.nil()) else {
            return Ok(());
        };
        if x == y && x != Nil::Either {
            return Ok(());
        }
        fail(
            b.span,
            "comparable-values",
            format!(
                "{} and {} are not equal when one is `null` and the other `undefined`: give each side a value with `??` first",
                self.name(l),
                self.name(r)
            ),
        )
    }

    fn common(&mut self, b: &Pair<'s>, l: &Expr, r: &Expr) -> C<Ty> {
        if self.rigid && (self.t.any_type(&l.ty) || self.t.any_type(&r.ty)) {
            return self.one_compared(b, l, r);
        }
        self.same_nothing(b, &l.ty, &r.ty)?;
        if [l, r].iter().any(|x| matches!(x.ty.there(), Ty::Mix(..))) {
            return self.common_mix(b, l, r);
        }
        let (x, y) = (l.ty.there(), r.ty.there());
        let ty = match (x, y) {
            (Ty::NullLit | Ty::Never, Ty::NullLit | Ty::Never) => Ty::Bool,
            (Ty::NullLit | Ty::Never, t) | (t, Ty::NullLit | Ty::Never) => t.clone(),
            (Ty::Lits(x), Ty::Lits(y)) => {
                let (x, y) = (*x, *y);
                self.both_lits(x, y)
            }
            (Ty::Lits(_), Ty::Str) => self.lits_or_text(x, r),
            (Ty::Str, Ty::Lits(_)) => self.lits_or_text(y, l),
            (Ty::Num(x), Ty::Num(y)) => match mixed(*x, *y) {
                Some(k) => Ty::Num(k),
                None => return self.mixed_numbers(b.span, *x, *y),
            },
            (x, y) if x == y => x.clone(),
            (x, y) if self.one_place(y, x) => x.clone(),
            (x, y) if self.one_place(x, y) => y.clone(),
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
        if let Some(kind) = self.dated(&ty) {
            return self.dates_equal(kind, b, &l.ty, &r.ty);
        }
        if self.patterned(&ty) == Some(PATTERN) {
            return fail(
                b.span,
                "comparable-values",
                "`===` would ask whether two patterns are the same object: compare their texts, `a.source === b.source`",
            );
        }
        if !self.t.compared(&ty) {
            return fail(
                b.span,
                "comparable-values",
                format!("cannot compare {} with ===", self.name(&l.ty)),
            );
        }
        Ok(ty)
    }

    fn one_place(&self, from: &Ty, to: &Ty) -> bool {
        self.t.by_place(from) && self.t.by_place(to) && self.t.assignable(from, to)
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
        let told = [&l, &r].map(|x| self.told_from(x).is_some());
        for (x, other, by) in [(&l, &r, told[1]), (&r, &l, told[0])] {
            if !by && !holds_original(&other.ty) {
                self.not_told(x)?;
            }
        }
        let (l, r) = (self.as_it_was(l), self.as_it_was(r));
        let any = [&l, &r].iter().any(|x| self.t.any_type(&x.ty));
        let (l, r) = match any {
            true => (l, r),
            false => (self.apparent(l), self.apparent(r)),
        };
        let ty = self.common(b, &l, &r)?;
        let apart = self.can_be_same(b.span, &Fact::of(&l), &Fact::of(&r));
        let apart = match apart {
            Err(e) if !b.by_case && !self.in_instance() => return Err(e),
            apart => apart.is_err() && self.in_instance(),
        };
        let (fl, fr) = (Fact::there(&l), Fact::there(&r));
        let left = b.owner.clone().or_else(|| owner(&l));
        let right = owner(&r);
        let (mut same, mut other) = (self.fr().flow.clone(), self.fr().flow.clone());
        let sides = [
            (b.left, &fl, &fr, left.as_ref()),
            (b.right, &fr, &fl, right.as_ref()),
        ];
        for ((e, mine, theirs, on), told) in sides.into_iter().zip(told) {
            if told || b.by_case && std::ptr::eq(e, b.right) {
                continue;
            }
            let cut = self.cut_chain(e).is_some();
            if cut && maybe(&theirs.ty) {
                continue;
            }
            self.learn_chain(&mut same, e);
            let Some(p) = self.path_of(e)? else {
                continue;
            };
            self.learn_part(&mut same, &p, on, self.when_same(mine, theirs));
            if !cut && let Some(f) = self.when_other(mine, theirs) {
                self.learn_from(&mut other, &p, on, (Some(mine), f));
            }
        }
        if apart {
            same = Flow::dead();
        }
        let equal = is_equal(b.op);
        let (l, r) = self.sides(l, r, &ty);
        let op = if equal {
            B::StrictEquality
        } else {
            B::StrictInequality
        };
        let kind = Kind::Compare(op, Box::new(l), Box::new(r));
        let x = Expr::new(kind, Ty::Bool, b.span);
        Ok(sided(x, equal, same, other))
    }

    fn sides(&self, l: Expr, r: Expr, ty: &Ty) -> (Expr, Expr) {
        let mix = |x: &Expr| matches!(x.ty.there(), Ty::Mix(..));
        let there = |x: &Expr| x.ty.nil().is_none();
        match (mix(&l), mix(&r)) {
            (true, false) if there(&r) => {
                let r = self.as_part(r, l.ty.there());
                (l, r)
            }
            (false, true) if there(&l) => {
                let l = self.as_part(l, r.ty.there());
                (l, r)
            }
            _ => {
                let ty = ty.clone().or(l.ty.nil()).or(r.ty.nil());
                (self.as_one(l, &ty), self.as_one(r, &ty))
            }
        }
    }

    fn as_one(&self, x: Expr, ty: &Ty) -> Expr {
        let x = self.as_lits(x, Some(ty).filter(|t| t.plain_lits().is_some()));
        self.convert(x, ty)
    }

    fn when_same(&self, mine: &Fact, theirs: &Fact) -> Fact {
        if theirs.ty == Ty::Never {
            return mine.clone();
        }
        if matches!(mine.ty.there(), Ty::Mix(..)) {
            return self.same_part(mine, theirs);
        }
        let base = if maybe(&theirs.ty) {
            mine.clone()
        } else {
            mine.clone().not_null()
        };
        let known = match (self.values(mine), self.values(theirs)) {
            (Some(a), Some(b)) => Some(a.shared(&b)),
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
        if matches!(mine.ty.there(), Ty::Mix(..)) {
            return self.other_part(mine, theirs);
        }
        let theirs_all = self.values(theirs)?;
        let only = theirs_all.single()?;
        if matches!(theirs.ty, Ty::Null(..)) {
            return None;
        }
        let known: Known = self.values(mine)?.only(|v| v != only);
        Some(Fact::new(mine.ty.clone(), Some(known)))
    }
}

fn sided(x: Expr, equal: bool, same: Flow, other: Flow) -> Test {
    let (yes, no) = if equal { (same, other) } else { (other, same) };
    Test { x, yes, no }
}
