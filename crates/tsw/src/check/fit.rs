use oxc_ast::ast::Expression;
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind};
use crate::known::{Known, Value};
use crate::types::{Num, Ty};

use super::flow::Fact;
use super::{C, Check, fail};

impl<'s> Check<'s> {
    pub(crate) fn expr_as(&mut self, e: &'s Expression<'s>, want: &Ty) -> C<Expr> {
        let got = self.expr(e, Some(want))?;
        self.fit_at(got, want, e.span(), true)
    }

    pub(crate) fn elem_as(&mut self, e: &'s Expression<'s>, want: &Fact) -> C<Expr> {
        let x = self.expr_as(e, &want.ty)?;
        self.within(x, want)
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
                "this list holds only {}, because it was made from those values: write its type where it is made, `const xs: {} = ...`",
                k.shown(" or "),
                self.name(&Ty::arr(ty.clone()))
            ),
        )
    }

    pub(crate) fn fit(&self, got: Expr, want: &Ty, span: Span) -> C<Expr> {
        self.fit_at(got, want, span, false)
    }

    fn fit_at(&self, got: Expr, want: &Ty, span: Span, fixable: bool) -> C<Expr> {
        if self.t.assignable(&got.ty, want) {
            return Ok(self.convert(got, want));
        }
        if self.fits_lits(&Fact::of(&got), want).is_some() {
            let lits = self.as_lits(got, Some(want));
            return Ok(self.convert(lits, want));
        }
        if self.fits_flag(&got, want) {
            return Ok(self.convert(got, want));
        }
        let t = &got.ty;
        self.list_mismatch(t, want, span)?;
        if self.t.assignable(&t.plain(), &want.plain()) {
            return self.ro_mismatch(t, want, span, fixable);
        }
        self.lits_mismatch(t, want, span)?;
        let (rule, hint) = match (t, want) {
            (Ty::Null(inner), w) if self.t.assignable(inner, w) => (
                "index-is-nullable",
                " (check `!== null` first, or use `??`)".to_owned(),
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
            _ => ("type-mismatch", self.why_not(t, want).unwrap_or_default()),
        };
        fail(
            span,
            rule,
            format!("expected {}, got {}{hint}", self.name(want), self.name(t)),
        )
    }

    fn fits_flag(&self, got: &Expr, want: &Ty) -> bool {
        let (t, null) = match (&got.ty, want) {
            (Ty::Null(g), Ty::Null(w)) => (w, **g == Ty::Bool),
            (g, Ty::Null(w)) => (w, *g == Ty::Bool),
            (g, w) => (&Box::new(w.clone()), *g == Ty::Bool),
        };
        let Ty::Is(b) = **t else {
            return false;
        };
        let own = self.values(&self.own(got));
        null && own.is_some_and(|k| k.vals.iter().all(|v| *v == Value::Bool(b)))
    }

    fn list_mismatch(&self, got: &Ty, want: &Ty, span: Span) -> C<()> {
        let want = match want {
            Ty::Null(t) => &**t,
            t => t,
        };
        let Ty::Array(el, ro, known) = got else {
            return Ok(());
        };
        let wide = Ty::Array(Box::new(el.clone().value()), *ro, known.clone());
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
        if got.ty == *want {
            return got;
        }
        let span = got.span;
        if matches!(got.kind, Kind::Null) {
            return Expr::new(Kind::Null, want.clone(), span);
        }
        Expr::new(Kind::Fit(Box::new(got)), want.clone(), span)
    }
}
