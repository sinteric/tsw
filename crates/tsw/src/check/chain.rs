use oxc_ast::ast::{BinaryExpression, BinaryOperator as B, Expression};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind, Step};
use crate::syntax::{flexible, unparen};
use crate::types::{Num, Ty};

use super::cond::Test;
use super::equal::null_side;
use super::members::nothing;
use super::widen::{Origin, mixed};
use super::{C, Check, fail, fail_fix};

pub(crate) fn is_eq(op: B) -> bool {
    matches!(
        op,
        B::StrictEquality | B::StrictInequality | B::Equality | B::Inequality
    )
}

pub(crate) fn is_equal(op: B) -> bool {
    matches!(op, B::StrictEquality | B::Equality)
}

pub(crate) fn is_strict(op: B) -> bool {
    matches!(op, B::StrictEquality | B::StrictInequality)
}

fn is_cmp(op: B) -> bool {
    matches!(
        op,
        B::LessThan | B::LessEqualThan | B::GreaterThan | B::GreaterEqualThan
    )
}

fn whole(t: &Ty) -> bool {
    match t {
        Ty::Null(t, _) => whole(t),
        t => t.int().is_some(),
    }
}

pub(crate) fn on_bits(op: B) -> bool {
    matches!(
        op,
        B::BitwiseAnd | B::BitwiseOR | B::BitwiseXOR | B::ShiftLeft | B::ShiftRight
    )
}

fn left_hint(op: B, exp: Option<&Ty>) -> Option<Ty> {
    match op {
        _ if is_cmp(op) => None,
        B::Division | B::Exponential if exp.is_none_or(whole) => Some(Ty::F64),
        _ => exp.cloned(),
    }
}

pub(crate) fn reject_op(b: &BinaryExpression<'_>) -> C<()> {
    match b.operator {
        B::Equality | B::Inequality if null_side(b).is_none() => fail(
            b.span,
            "strict-equality",
            "`==` and `!=` compare only with `null`: use `===` or `!==`",
        ),
        B::In => fail(
            b.span,
            "known-operator",
            "`in` is not allowed: ask a `Record` with `Object.hasOwn(record, key)`, and a value that may be left out with `!= null`",
        ),
        B::ShiftRightZeroFill => fail(
            b.span,
            "known-operator",
            "`>>>` is not part of the language: `>>` on a `u32` or a `u64` fills with zeros",
        ),
        _ => Ok(()),
    }
}

impl<'s> Check<'s> {
    pub(crate) fn binary(&mut self, b: &'s BinaryExpression<'s>, exp: Option<&Ty>) -> C<Expr> {
        reject_op(b)?;
        if is_eq(b.operator) {
            let Test { x, yes, no } = self.eq_test(b)?;
            self.f().flow = self.join(yes, no);
            return Ok(x);
        }
        if b.operator == B::Instanceof {
            return self.instance_value(b);
        }
        self.plain_binary(b, exp)
    }

    fn plain_binary(&mut self, b: &'s BinaryExpression<'s>, exp: Option<&Ty>) -> C<Expr> {
        let mut spine: Vec<(&'s BinaryExpression<'s>, Option<Ty>)> =
            vec![(b, exp.map(|t| t.there().clone()))];
        let mut top = b;
        while let Expression::BinaryExpression(l) = &top.left {
            if is_eq(l.operator) || l.operator == B::Instanceof {
                break;
            }
            let hint = spine.last().and_then(|(_, h)| h.as_ref());
            spine.push((l, left_hint(top.operator, hint)));
            top = l;
        }
        let k = spine.len();
        let mut flex = vec![false; k];
        flex[k - 1] = flexible(self.src, &spine[k - 1].0.left);
        for i in (0..k - 1).rev() {
            let c = spine[i + 1].0;
            flex[i] = matches!(c.operator, B::Addition | B::Subtraction | B::Multiplication)
                && flex[i + 1]
                && flexible(self.src, &c.right);
        }
        let decides = (0..k).find(|&i| flex[i] && !flexible(self.src, &spine[i].0.right));
        let last = decides.unwrap_or(k - 1);
        for (n, _) in &spine[1..=last] {
            reject_op(n)?;
        }
        let (n, nexp) = &spine[last];
        let hint = left_hint(n.operator, nexp.as_ref());
        let mut done = if decides.is_some() {
            self.right_first(n, hint.as_ref())?
        } else {
            let l = self.expr(&n.left, hint.as_ref())?;
            self.step(n, l)?
        };
        for (n, _) in spine[..last].iter().rev() {
            done = self.step(n, done)?;
        }
        Ok(done)
    }

    fn right_first(&mut self, n: &'s BinaryExpression<'s>, hint: Option<&Ty>) -> C<Expr> {
        let r = self.expr(&n.right, hint)?;
        if r.ty == Ty::Dec {
            return self.dec_op(n);
        }
        if n.operator == B::Addition && r.ty == Ty::Str {
            self.mixed_add(&Ty::I64, &r.ty, n.span)?;
        }
        let hint = (!self.loose(&n.right, &r)).then_some(&r.ty);
        let l = self.expr(&n.left, hint)?;
        self.pair(n, l, r)
    }

    fn step(&mut self, n: &'s BinaryExpression<'s>, l: Expr) -> C<Expr> {
        let l = match self.t.bound(&l.ty) {
            Ty::Lits(_) => self.convert(self.apparent(l), &Ty::Str),
            _ => l,
        };
        let hint = (l.ty != Ty::Dec && !self.loose(&n.left, &l)).then(|| l.ty.clone());
        let r = self.expr(&n.right, hint.as_ref())?;
        self.pair(n, l, r)
    }

    fn pair(&mut self, n: &'s BinaryExpression<'s>, l: Expr, r: Expr) -> C<Expr> {
        if is_cmp(n.operator) && self.any_order(&l.ty, &r.ty) {
            return Ok(compare(n, l, r));
        }
        let joined = n.operator == B::Addition && (l.ty == Ty::Str || r.ty == Ty::Str);
        let ordered = is_cmp(n.operator) && l.ty == r.ty;
        if !joined && !ordered {
            self.asked_for(&l.ty, &n.left)?;
            self.asked_for(&r.ty, &n.right)?;
        }
        let (l, r) = (self.apparent(l), self.apparent(r));
        for (x, e) in [(&l, &n.left), (&r, &n.right)] {
            if let Ty::Param(_) = x.ty.there() {
                return self.no_sum(&x.ty, e.span());
            }
            if let Ty::Mix(..) = x.ty.there() {
                return self.one_part_first(&x.ty, e.span());
            }
        }
        if n.operator == B::Addition {
            self.mixed_add(&l.ty, &r.ty, n.span)?;
        }
        if l.ty == Ty::Dec || r.ty == Ty::Dec {
            return self.dec_op(n);
        }
        if on_bits(n.operator) {
            self.bits_ok(n, &l, &r)?;
        }
        let (Ty::Num(a), Ty::Num(b)) = (&l.ty, &r.ty) else {
            let r = self.fit(r, &l.ty, n.right.span())?;
            return self.apply(n, l, r);
        };
        let fractions = matches!(n.operator, B::Division | B::Exponential);
        let ty = match mixed(*a, *b) {
            Some(k) if fractions && !k.is_float() => Ty::F64,
            Some(k) => Ty::Num(k),
            None => return self.mixed_numbers(n.span, *a, *b),
        };
        if n.operator == B::Exponential {
            return self.power(n, l, r, &ty);
        }
        let (l, r) = (self.convert(l, &ty), self.convert(r, &ty));
        self.apply(n, l, r)
    }

    fn bits_ok(&self, n: &'s BinaryExpression<'s>, l: &Expr, r: &Expr) -> C<()> {
        if l.ty != Ty::I64 || r.ty != Ty::I64 {
            return Ok(());
        }
        if !self.loose(&n.left, l) || !self.loose(&n.right, r) {
            return Ok(());
        }
        let named = if flexible(self.src, &n.left) {
            &n.right
        } else {
            &n.left
        };
        self.loose_bits(n.operator.as_str(), named, self.named_origin(named))
    }

    pub(crate) fn loose_bits<T>(
        &self,
        op: &str,
        e: &'s Expression<'s>,
        from: Option<Origin<'s>>,
    ) -> C<T> {
        let at = unparen(e).span();
        if let Some((end, name)) = from.and_then(|from| self.declared_at(&from)) {
            return fail_fix(
                at,
                "bits-need-a-type",
                format!(
                    "`{op}` works on the bits of an integer type, and no type is written for `{name}`: write one where it is declared, `{name}: i64`, or one with fewer bits, like `u32`"
                ),
                Some((Span::new(end, end), ": i64".to_owned())),
            );
        }
        let text = self.text(at);
        fail_fix(
            at,
            "bits-need-a-type",
            format!(
                "`{op}` works on the bits of an integer type, and no type is written for `{text}`: convert it, `toI64({text})`"
            ),
            Some((at, format!("toI64({text})"))),
        )
    }

    pub(crate) fn mixed_numbers<T>(&self, span: Span, a: Num, b: Num) -> C<T> {
        fail(
            span,
            "no-mixed-numbers",
            format!(
                "cannot mix {} and {}: convert one side with `{}(...)` or `{}(...)`; a number written without a type, like `const k = 2`, is i64",
                a.name(),
                b.name(),
                a.conv(),
                b.conv()
            ),
        )
    }

    fn apply(&self, n: &'s BinaryExpression<'s>, l: Expr, r: Expr) -> C<Expr> {
        if is_cmp(n.operator) {
            return match &l.ty {
                Ty::Str | Ty::Num(_) => Ok(compare(n, l, r)),
                t if self.dated(t).is_some() => self.dates_ordered(n, &l.ty, &r.ty),
                t => fail(
                    n.span,
                    "comparable-values",
                    format!("cannot order {}", self.name(t)),
                ),
            };
        }
        self.arith_ok(n.operator, &l.ty, n.span)?;
        let ty = l.ty.clone();
        let loose = !on_bits(n.operator) && self.loose(&n.left, &l) && self.loose(&n.right, &r);
        if ty == Ty::Str {
            let mut parts = match l.kind {
                Kind::Join(parts) => parts,
                kind => vec![Expr { kind, ..l }],
            };
            parts.push(r);
            return Ok(Expr::new(Kind::Join(parts), ty, n.span));
        }
        let step = Step {
            op: n.operator,
            right: r,
            span: n.span,
        };
        let kind = match l.kind {
            Kind::Chain(first, mut steps) => {
                steps.push(step);
                Kind::Chain(first, steps)
            }
            kind => Kind::Chain(Box::new(Expr { kind, ..l }), vec![step]),
        };
        Ok(Expr {
            loose,
            ..Expr::new(kind, ty, n.span)
        })
    }

    pub(crate) fn arith_ok(&self, op: B, t: &Ty, span: Span) -> C<()> {
        match (op, t) {
            (_, Ty::Num(n)) => self.num_ok(op, *n, span),
            (B::Addition, Ty::Str) => Ok(()),
            (_, Ty::Dec) => fail(
                span,
                "decimal-methods",
                format!(
                    "`{}` does not work on decimal: assign the result of a method, like `total = total.add(x)`",
                    op.as_str()
                ),
            ),
            (_, Ty::Null(..)) => fail(
                span,
                "index-is-nullable",
                format!(
                    "{} may be {}: {}, or use `??`",
                    self.name(t),
                    nothing(t),
                    self.how_to_check(t, span)
                ),
            ),
            (B::Subtraction, _) if self.dated(t).is_some() => fail(
                span,
                "known-operator",
                "`-` does not work on dates: `a.until(b)` is the time from `a` to `b`, and `a.subtract({ days: 1 })` goes back",
            ),
            (_, Ty::Mix(..)) => self.many_parts(t, None, span),
            _ => no_operator(span, &self.name(t)),
        }
    }

    fn num_ok(&self, op: B, n: Num, span: Span) -> C<()> {
        let float = n.is_float();
        match op {
            B::Addition
            | B::Subtraction
            | B::Multiplication
            | B::Division
            | B::Remainder
            | B::Exponential => Ok(()),
            B::BitwiseAnd | B::BitwiseOR | B::BitwiseXOR | B::ShiftLeft | B::ShiftRight
                if !float =>
            {
                Ok(())
            }
            _ => no_operator(span, n.name()),
        }
    }

    pub(crate) fn mixed_add(&self, l: &Ty, r: &Ty, span: Span) -> C<()> {
        let scalar =
            |t: &Ty| matches!(t, Ty::Num(_) | Ty::Bool | Ty::Dec) || self.dated(t).is_some();
        let other = match (l, r) {
            (Ty::Str, r) if scalar(r) => r,
            (l, Ty::Str) if scalar(l) => l,
            _ => return Ok(()),
        };
        fail(
            span,
            "string-plus-string",
            format!(
                "cannot add string and {}: `+` joins two strings only; put the value in a template, `text ${{value}}`",
                self.name(other)
            ),
        )
    }
}

fn no_operator<T>(span: Span, name: &str) -> C<T> {
    fail(
        span,
        "known-operator",
        format!("operator not defined for {name}"),
    )
}

fn compare(n: &BinaryExpression<'_>, l: Expr, r: Expr) -> Expr {
    let kind = Kind::Compare(n.operator, Box::new(l), Box::new(r));
    Expr::new(kind, Ty::Bool, n.span)
}
