use oxc_ast::ast::{BinaryOperator, Expression};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind, Lib};
use crate::known::{Known, Value};
use crate::mixes::unfolded;
use crate::syntax::{float_lit, unparen};
use crate::types::{Nil, Num, Seal, Shape, Ty};

use super::echoes::MAY_BE_NULL;
use super::equal::MISSING;
use super::flow::Fact;
use super::unknown::is_unknown;
use super::widen::number_of;
use super::{C, Check, fail, fail_fix};

impl<'s> Check<'s> {
    pub(crate) fn expr_as(&mut self, e: &'s Expression<'s>, want: &Ty) -> C<Expr> {
        if let Some(kind) = self.like(want).filter(|_| !self.in_library(e.span())) {
            return self.as_like(e, kind, want);
        }
        let got = self.expr(e, Some(want))?;
        self.fitted(got, e, want)
    }

    fn fitted(&mut self, got: Expr, e: &'s Expression<'s>, want: &Ty) -> C<Expr> {
        if self.t.open(want) {
            return self.own_type(got);
        }
        let got = self.adapted(got, want, None)?;
        let ty = got.ty.clone();
        let done = self.fit_at(got, want, e.span(), true);
        if done.is_ok() {
            return done;
        }
        let from = self.written_at(e);
        if self.widen_all(&from, &ty, want) {
            return Ok(self.assumed(want, e.span()));
        }
        match (ty, want.int()) {
            (Ty::F64, Some(k)) => self.not_whole(e, k),
            _ => done,
        }
    }

    pub(crate) fn place_as(&mut self, e: &'s Expression<'s>) -> C<Expr> {
        self.count_as(e, &Ty::I64)
    }

    pub(crate) fn count_as(&mut self, e: &'s Expression<'s>, want: &Ty) -> C<Expr> {
        let got = self.expr(e, Some(want))?;
        let float = got.ty.num().is_some_and(Num::is_float);
        if !float || self.divides_whole(e) {
            return self.fitted(got, e, want);
        }
        let known = got.known.iter().flat_map(|k| k.vals.iter());
        let part = |v: &Value| matches!(v, Value::Num(v) if f64::from_bits(*v).fract() != 0.0);
        if float_lit(self.src, unparen(e)) || known.clone().any(part) {
            return self.not_whole(e, Num::I64);
        }
        let span = got.span;
        let whole = Expr::new(Kind::Lib(Lib::Whole, vec![got]), Ty::I64, span);
        Ok(self.convert(whole, want))
    }

    fn divides_whole(&mut self, e: &'s Expression<'s>) -> bool {
        let Expression::BinaryExpression(b) = unparen(e) else {
            return false;
        };
        let mut whole = |e: &'s Expression<'s>| {
            let x = self.tried(|s| s.expr(e, None));
            x.is_some_and(|x| x.ty.int().is_some())
        };
        b.operator == BinaryOperator::Division && whole(&b.left) && whole(&b.right)
    }

    fn not_whole<T>(&self, e: &'s Expression<'s>, k: Num) -> C<T> {
        let at = e.span();
        let e = unparen(e);
        let text = self.text(at);
        let name = k.name();
        let a = if name.starts_with('u') { "a" } else { "an" };
        if float_lit(self.src, e) {
            return fail(at, "number-in-range", format!("{text} is not {a} {name}"));
        }
        if let Expression::BinaryExpression(b) = e
            && b.operator == BinaryOperator::Division
        {
            let (l, r) = (self.text(b.left.span()), self.text(b.right.span()));
            return fail_fix(
                at,
                "int-division",
                format!(
                    "`/` gives a number, and this place takes {a} {name}: `idiv({l}, {r})` divides whole numbers and drops the rest"
                ),
                Some((at, format!("idiv({l}, {r})"))),
            );
        }
        let to = k.conv();
        fail_fix(
            at,
            "no-mixed-numbers",
            format!(
                "expected {name}, got f64: a number does not become {a} {name} by itself, so convert it, `{to}({text})`, which drops the part after the point"
            ),
            Some((at, format!("{to}({text})"))),
        )
    }

    pub(crate) fn elem_as(&mut self, e: &'s Expression<'s>, want: &Fact) -> C<Expr> {
        if let Some(x) = self.formed_as(e, want) {
            return Ok(x);
        }
        let x = self.expr_as(e, &want.ty)?;
        self.within(x, want)
    }

    pub(crate) fn formed_as(&mut self, e: &'s Expression<'s>, want: &Fact) -> Option<Expr> {
        want.known.as_ref().filter(|k| k.has_form())?;
        self.tried(|s| s.expr_as(e, &want.clone().held()))
    }

    pub(crate) fn within(&self, x: Expr, want: &Fact) -> C<Expr> {
        let Some(k) = &want.known else {
            return Ok(x);
        };
        let own = self.own(&x);
        if own.ty == Ty::NullLit || own.known.is_some_and(|v| v.within(k)) {
            return Ok(x);
        }
        self.outside(k, &want.ty, x.span)
    }

    pub(crate) fn outside<T>(&self, k: &Known, ty: &Ty, span: Span) -> C<T> {
        fail(
            span,
            "known-literal",
            format!(
                "only {} fits here, because this place took its type from those values: write its type, with `{}`, where it is declared",
                k.shown(" or "),
                self.name(ty)
            ),
        )
    }

    pub(crate) fn fit(&self, got: Expr, want: &Ty, span: Span) -> C<Expr> {
        self.fit_at(got, want, span, false)
    }

    fn fit_at(&self, got: Expr, want: &Ty, span: Span, fixable: bool) -> C<Expr> {
        self.goes_in(&got, want, span, fixable)?;
        let mix = matches!(want.there(), Ty::Mix(..) | Ty::Unknown);
        let whole = mix || self.t.assignable(&got.ty, want);
        let got = if whole {
            got
        } else {
            self.as_lits(got, Some(want))
        };
        Ok(self.convert(got, want))
    }

    pub(crate) fn goes_in(&self, got: &Expr, want: &Ty, span: Span, fixable: bool) -> C<()> {
        if matches!(want.there(), Ty::Mix(..)) {
            return self.goes_in_part(got, want, span);
        }
        if *want.there() == Ty::Unknown {
            return self.goes_in_unknown(got, want, span);
        }
        let fact = Fact::of(got);
        if self.t.assignable(&got.ty, want)
            || self.fits_lits(&fact, want).is_some()
            || self.fits_nums(&fact, want)
            || self.fits_forms(&fact, want)
            || self.fits_flag(&self.own_flag(got), want)
        {
            return Ok(());
        }
        let t = &got.ty;
        self.list_mismatch(t, want, span)?;
        if self.t.assignable(&t.plain(), &want.plain()) {
            return self.ro_mismatch(t, want, span, fixable);
        }
        self.lits_mismatch(t, got.known.as_ref(), want, span)?;
        let (rule, hint) = match (t, want) {
            (Ty::Null(_, n), Ty::Null(_, m)) if !n.fits(*m) => {
                return self.missing_not_null(t, want, span, fixable);
            }
            (Ty::NullLit, Ty::Null(_, Nil::Missing)) => {
                return fail(
                    span,
                    MISSING,
                    format!(
                        "{} may be left out, but it is never `null`: leave it out, or write its type with `| null`",
                        self.name(want)
                    ),
                );
            }
            (t, w) if is_unknown(t) || self.is_told(t, w) => {
                (super::parts::RULE, self.unknown_as(w, self.text(span)))
            }
            (Ty::Null(_, _), Ty::Places) => {
                (MAY_BE_NULL, format!(" ({})", self.how_to_check(t, span)))
            }
            (Ty::Null(inner, _), w) if self.t.assignable(inner, w) => (
                MAY_BE_NULL,
                format!(
                    " ({}, or use `??`{})",
                    self.how_to_check(t, span),
                    self.always_there(span)
                ),
            ),
            (Ty::Num(Num::I64), Ty::Num(k)) => (
                "no-mixed-numbers",
                format!(
                    " (convert with `{}(...)`; a number written without a type, like `const k = 2`, is i64, so write `const k: {} = 2`)",
                    k.conv(),
                    if *k == Num::F64 { "number" } else { k.name() }
                ),
            ),
            (Ty::Num(_), Ty::Num(k)) => (
                "no-mixed-numbers",
                format!(" (convert with `{}(...)`)", k.conv()),
            ),
            (Ty::Str | Ty::Lits(_), Ty::Array(el, ..)) if **el == Ty::Num(Num::U8) => {
                let call = format!("toUtf8({})", self.text(span));
                let msg = format!(
                    "expected {}, got {}: the bytes of a text are `{call}`",
                    self.name(want),
                    self.name(t)
                );
                return fail_fix(span, "type-mismatch", msg, fixable.then_some((span, call)));
            }
            (Ty::Array(el, ..), Ty::Str) if **el == Ty::Num(Num::U8) => (
                "type-mismatch",
                " (`parseUtf8(bytes)` reads the text in them)".to_owned(),
            ),
            (mix @ Ty::Mix(..), _)
                if self.t.parts(mix).iter().any(|p| self.t.assignable(p, want)) =>
            {
                (
                    super::parts::RULE,
                    self.first_test(mix, Some(span), Some(want)),
                )
            }
            (Ty::Array(a, ..), w) if self.takes_a_copy(a, w) => {
                return self.kept_in_another_form(t, want, span, fixable);
            }
            (Ty::Struct(st, _), Ty::Array(to, seal, _)) if self.tuple_of_only(*st, to) => {
                return self.tuple_no_list(t, want, span, fixable && *seal != Seal::Open);
            }
            _ => ("type-mismatch", self.why_not(t, want).unwrap_or_default()),
        };
        let left = got.known.as_ref().filter(|_| *want == Ty::Never);
        let own = left.map_or_else(|| self.name(t), |k| k.shown(" or "));
        fail_fix(
            span,
            rule,
            format!("expected {}, got {own}{hint}", self.name(want)),
            (rule == MAY_BE_NULL)
                .then(|| self.say_there(span))
                .flatten(),
        )
    }

    fn takes_a_copy(&self, from: &Ty, want: &Ty) -> bool {
        match want.there() {
            Ty::Array(_, Seal::Open, _) => false,
            Ty::Array(to, ..) => self.t.assignable(from, to),
            _ => false,
        }
    }

    fn kept_in_another_form<T>(&self, t: &Ty, want: &Ty, span: Span, fixable: bool) -> C<T> {
        let copy = format!("[...{}]", self.text(span));
        fail_fix(
            span,
            "type-mismatch",
            format!(
                "expected {}, got {} (its elements are kept in another form there: copy it, `{copy}`)",
                self.name(want),
                self.name(t)
            ),
            fixable.then_some((span, copy)),
        )
    }

    fn tuple_of_only(&self, st: usize, el: &Ty) -> bool {
        self.t.structs[st].shape == Shape::Tuple
            && (self.t.fields(st).iter()).all(|(_, ty)| self.t.assignable(ty, el))
    }

    fn tuple_no_list<T>(&self, t: &Ty, want: &Ty, span: Span, fixable: bool) -> C<T> {
        let copy = format!("[...{}]", self.text(span));
        let (want, t) = (self.name(want), self.name(t));
        fail_fix(
            span,
            "type-mismatch",
            format!(
                "expected {want}, got {t} (a tuple is kept in another form than a list: copy it, `{copy}`)"
            ),
            fixable.then_some((span, copy)),
        )
    }

    fn missing_not_null<T>(&self, t: &Ty, want: &Ty, span: Span, fixable: bool) -> C<T> {
        let text = self.text(span);
        let takes_null = want.nil() == Some(Nil::Null);
        let whole = t.clone().or_null();
        let whole = self.t.assignable(&whole, &want.clone().or(t.nil()));
        let fix = whole && fixable && takes_null;
        let write = if takes_null {
            format!(", so write `{text} ?? null`")
        } else {
            String::new()
        };
        let (want, t) = (self.name(want), self.name(t));
        fail_fix(
            span,
            MISSING,
            format!(
                "expected {want}, got {t}: a value that is missing is `undefined`, not `null`{write}"
            ),
            fix.then(|| (span, format!("({text} ?? null)"))),
        )
    }

    fn own_flag(&self, got: &Expr) -> Fact {
        Fact {
            known: self.values(&self.own(got)),
            ty: got.ty.clone(),
        }
    }

    pub(crate) fn fits_flag(&self, got: &Fact, want: &Ty) -> bool {
        let (t, null) = match (&got.ty, want) {
            (Ty::Null(g, n), Ty::Null(w, m)) => (w, n.fits(*m) && **g == Ty::Bool),
            (g, Ty::Null(w, _)) => (w, *g == Ty::Bool),
            (g, w) => (&Box::new(w.clone()), *g == Ty::Bool),
        };
        let Ty::Is(b) = **t else {
            return false;
        };
        let own = self.values(got);
        null && own.is_some_and(|k| k.vals.iter().all(|v| *v == Value::Bool(b)))
    }

    fn list_mismatch(&self, got: &Ty, want: &Ty, span: Span) -> C<()> {
        let want = match want {
            Ty::Null(t, _) => &**t,
            t => t,
        };
        let Ty::Array(el, seal, known) = got else {
            return Ok(());
        };
        let wide = Ty::Array(Box::new(el.clone().value()), *seal, known.clone());
        if wide == *got || !self.t.assignable(&wide, want) {
            return Ok(());
        }
        fail(
            span,
            "type-mismatch",
            format!(
                "expected {}, got {}, a list made from only that kind: write its type where it is made, `const xs: {} = ...`",
                self.name(want),
                self.name(got),
                self.name(want)
            ),
        )
    }

    pub(crate) fn convert(&self, got: Expr, want: &Ty) -> Expr {
        let got = match want.there() {
            Ty::Unknown => self.as_it_was(got),
            _ => got,
        };
        let (want, own) = &want.clone().opened();
        let form = own.as_ref().filter(|k| k.has_form());
        let form = form.map(|own| own.met_by(got.known.as_ref()));
        if got.ty == *want {
            let known = form.or_else(|| got.known.clone());
            return Expr { known, ..got };
        }
        if *want.there() == Ty::Unknown && unfolded(want) == unfolded(&got.ty) {
            return Expr {
                ty: want.clone(),
                ..got
            };
        }
        let got = match (unfolded(want).there(), got.ty.there()) {
            (_, Ty::Unknown) => got,
            (Ty::Mix(..), Ty::Mix(..) | Ty::NullLit | Ty::Never) => got,
            (mix @ Ty::Mix(..), _) => self.as_part(got, mix),
            _ => got,
        };
        let span = got.span;
        if matches!(got.kind, Kind::Null) {
            return Expr::new(Kind::Null, want.clone(), span);
        }
        let mix = matches!(want.there(), Ty::Mix(..) | Ty::Unknown);
        let loose = got.loose && !mix;
        let known = match number_of(&got.ty) {
            Some(_) if !mix => got.known.clone(),
            _ => form.or_else(|| got.known.clone().filter(|k| !mix && k.has_form())),
        };
        let x = Expr::new(Kind::Fit(Box::new(got)), want.clone(), span);
        Expr { loose, ..x }.with(known)
    }
}
