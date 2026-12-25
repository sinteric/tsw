use oxc_ast::ast::Expression;
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind};
use crate::types::{Num, Ty};

use super::{C, Check, fail};

impl<'s> Check<'s> {
    pub(crate) fn expr_as(&mut self, e: &'s Expression<'s>, want: &Ty) -> C<Expr> {
        let got = self.expr(e, Some(want))?;
        self.fit_at(got, want, e.span(), true)
    }

    pub(crate) fn fit(&self, got: Expr, want: &Ty, span: Span) -> C<Expr> {
        self.fit_at(got, want, span, false)
    }

    fn fit_at(&self, got: Expr, want: &Ty, span: Span, fixable: bool) -> C<Expr> {
        if self.t.assignable(&got.ty, want) {
            return Ok(self.convert(got, want));
        }
        let t = &got.ty;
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
            _ => ("type-mismatch", String::new()),
        };
        fail(
            span,
            rule,
            format!("expected {}, got {}{hint}", self.name(want), self.name(t)),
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
