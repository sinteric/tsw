use oxc_ast::ast::{Expression, UnaryOperator};
use oxc_span::Span;

use crate::ir::Expr;
use crate::mixes::{Sort, unfolded};
use crate::syntax::unparen;
use crate::types::{Nil, Ty};

use super::equal::{MISSING, Pair};
use super::flow::Fact;
use super::{C, Check, fail};

pub(super) const RULE: &str = "typeof-first";

impl<'s> Check<'s> {
    pub(crate) fn part_meant(&self, mix: &Ty, e: &Expression<'_>) -> Option<Ty> {
        let e = unparen(e);
        let wanted = |s: Sort| match e {
            Expression::ArrayExpression(_) => s == Sort::List,
            Expression::ObjectExpression(_) | Expression::NewExpression(_) => s == Sort::Object,
            Expression::ArrowFunctionExpression(_) | Expression::Identifier(_) => {
                s == Sort::Function
            }
            Expression::StringLiteral(_) => s == Sort::Literal,
            Expression::TemplateLiteral(_) => matches!(s, Sort::Text | Sort::Literal),
            Expression::NumericLiteral(_) => matches!(s, Sort::Number(_)),
            Expression::UnaryExpression(u) => {
                u.operator == UnaryOperator::UnaryNegation && matches!(s, Sort::Number(_))
            }
            Expression::BinaryExpression(_) => matches!(s, Sort::Number(_)),
            _ => false,
        };
        let mut all = self.t.parts(mix).into_iter();
        all.find(|t| self.t.sort(t).is_some_and(wanted))
    }

    pub(crate) fn part_taking(&self, got: &Expr, mix: &Ty) -> Option<Ty> {
        self.part_taking_fact(&Fact::of(got), mix)
    }

    pub(crate) fn part_taking_fact(&self, got: &Fact, mix: &Ty) -> Option<Ty> {
        let there = got.clone().not_null();
        if there.ty == Ty::Never {
            return None;
        }
        self.t.part_for(mix, &there.ty).or_else(|| {
            let mut all = self.t.parts(mix).into_iter();
            all.find(|t| {
                self.fits_lits(&there, t).is_some()
                    || self.fits_nums(&there, t)
                    || self.fits_forms(&there, t)
                    || self.fits_flag(&there, t)
            })
        })
    }

    pub(crate) fn as_part(&self, got: Expr, mix: &Ty) -> Expr {
        let Some(part) = self.part_taking(&got, mix) else {
            return got;
        };
        let want = part.or(got.ty.nil());
        let got = self.as_lits(got, Some(&want));
        self.convert(got, &want)
    }

    pub(crate) fn goes_in_part(&self, got: &Expr, want: &Ty, span: Span) -> C<()> {
        let t = &got.ty;
        if self.t.assignable(t, want) {
            return Ok(());
        }
        let nil = t
            .nil()
            .is_none_or(|n| want.nil().is_some_and(|m| n.fits(m)));
        if nil && self.part_taking(got, want.there()).is_some() {
            return Ok(());
        }
        if !nil && matches!(want.nil(), Some(Nil::Null | Nil::Missing)) {
            let what = if want.nil() == Some(Nil::Null) {
                "a value that is missing is `undefined`, not `null`: write `x ?? null`"
            } else {
                "it may be left out, but it is never `null`"
            };
            return fail(
                span,
                MISSING,
                format!("expected {}, got {}: {what}", self.name(want), self.name(t)),
            );
        }
        if !nil && self.part_taking(got, want).is_some() {
            return self.maybe_null(t, span);
        }
        if self.t.assignable(&t.plain(), &want.plain()) {
            return self.ro_mismatch(t, want, span, false);
        }
        if let Some(part) = self.t.part_with(want.there(), t.there()) {
            self.goes_in(got, &part.or(want.nil()), span, false)?;
            unreachable!("a value that fits a part fits the union");
        }
        fail(
            span,
            "type-mismatch",
            format!("expected {}, got {}", self.name(want), self.name(t)),
        )
    }

    pub(crate) fn common_mix(&self, b: &Pair<'s>, l: &Expr, r: &Expr) -> C<Ty> {
        let (x, y) = (l.ty.there(), r.ty.there());
        let nothing = |t: &Ty| matches!(t, Ty::NullLit | Ty::Never);
        let ty = match (x, y) {
            (x, y) if nothing(y) => Some(x.clone()),
            (x, y) if nothing(x) => Some(y.clone()),
            (Ty::Mix(..), Ty::Mix(..)) if self.t.assignable(y, x) => Some(x.clone()),
            (Ty::Mix(..), Ty::Mix(..)) => self.t.assignable(x, y).then(|| y.clone()),
            (Ty::Mix(..), _) => self.part_taking(r, x).map(|_| x.clone()),
            _ => self.part_taking(l, y).map(|_| y.clone()),
        };
        let Some(ty) = ty else {
            return fail(
                b.span,
                "comparable-values",
                format!(
                    "cannot compare {} with {}",
                    self.name(&l.ty),
                    self.name(&r.ty)
                ),
            );
        };
        let other = if ty == *x { y } else { x };
        let parts = self.t.parts(other).into_iter();
        let mut parts = parts.filter(|t| !nothing(t));
        if let Some(t) = parts.find(|t| !self.t.compared(t)) {
            return fail(
                b.span,
                "comparable-values",
                format!(
                    "{} may be {}, which `===` does not compare: tell which kind it is first",
                    self.name(other),
                    self.name(&t)
                ),
            );
        }
        Ok(ty)
    }

    pub(crate) fn first_test(&self, t: &Ty, at: Option<Span>, want: Option<&Ty>) -> String {
        let parts = self.t.parts(unfolded(t).there());
        let word = |t: &Ty| self.t.words(t).first().copied();
        let shown = if self.holds_unknown(t) {
            parts.first()
        } else {
            parts.last()
        };
        let word = want.map_or_else(|| shown.and_then(word), |t| word(t.there()));
        let alone = parts
            .iter()
            .filter(|t| self.t.words(t).first().copied() == word);
        let list = |t: &Ty| self.t.sort(t) == Some(Sort::List);
        let how = match (at.map(|at| self.text(at)), word) {
            (None, _) => "`typeof`".to_owned(),
            (Some(text), Some(word)) if alone.count() == 1 => {
                format!("`typeof {text} === \"{word}\"`")
            }
            (Some(text), _) if parts.iter().any(list) => format!("`Array.isArray({text})`"),
            _ => "`instanceof`".to_owned(),
        };
        format!(": tell which kind it is first, with {how}")
    }

    pub(crate) fn one_part_first<T>(&self, t: &Ty, at: Span) -> C<T> {
        self.many_parts(t, Some(at), at)
    }

    pub(crate) fn many_parts<T>(&self, t: &Ty, on: Option<Span>, at: Span) -> C<T> {
        let how = self.first_test(t, on, None);
        fail(
            at,
            RULE,
            format!("{} may be of several kinds here{how}", self.name(t)),
        )
    }

    pub(crate) fn parts_at<T>(&self, t: &Ty, name: &str, at: Span) -> C<T> {
        let text = self.text(at);
        let on = text.strip_suffix(name).and_then(|on| on.strip_suffix('.'));
        let on = on.map(|on| on.strip_suffix('?').unwrap_or(on).len());
        let on = on.map(|n| Span::sized(at.start, n as u32));
        self.many_parts(t, on, at)
    }
}
