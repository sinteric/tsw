use oxc_ast::ast::{Expression, LogicalOperator};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind};
use crate::syntax::unparen;
use crate::types::{Fields, Ro, Shape, Ty};

use super::cond::Test;
use super::objlit::Prop;
use super::{C, Check, fail_fix};

fn nothing(e: &Expression<'_>) -> bool {
    match unparen(e) {
        Expression::ObjectExpression(o) => o.properties.is_empty(),
        Expression::NullLiteral(_) => true,
        _ => false,
    }
}

fn undefined(e: &Expression<'_>) -> bool {
    matches!(unparen(e), Expression::Identifier(id) if id.name == "undefined")
}

impl<'s> Check<'s> {
    pub(crate) fn not_undefined(&self, f: &Prop<'s>) -> C<()> {
        let Expression::ConditionalExpression(c) = unparen(f.value) else {
            return Ok(());
        };
        let given = |e: &Expression<'_>| match undefined(e) {
            true => "{}".to_owned(),
            false => {
                let key = self.text(Span::new(f.span.start, f.value.span().start));
                format!("{{ {key}{} }}", self.text(e.span()))
            }
        };
        if !undefined(&c.consequent) && !undefined(&c.alternate) {
            return Ok(());
        }
        let test = self.text(c.test.span());
        let (a, b) = (given(&c.consequent), given(&c.alternate));
        let text = format!("...({test} ? {a} : {b})");
        fail_fix(
            c.span,
            "no-undefined",
            format!(
                "`undefined` is not written: add `{}` only when it is there, `{text}`",
                f.name
            ),
            Some((f.span, text)),
        )
    }

    pub(crate) fn spread_value(&mut self, e: &'s Expression<'s>, want: Option<&Ty>) -> C<Expr> {
        let (test, given, when) = match unparen(e) {
            Expression::LogicalExpression(l) if l.operator == LogicalOperator::And => {
                (&l.left, &l.right, true)
            }
            Expression::ConditionalExpression(c) if nothing(&c.alternate) => {
                (&c.test, &c.consequent, true)
            }
            Expression::ConditionalExpression(c) if nothing(&c.consequent) => {
                (&c.test, &c.alternate, false)
            }
            _ => return self.expr(e, None),
        };
        let Test { x: test, yes, no } = self.cond(test)?;
        let (some, none) = if when { (yes, no) } else { (no, yes) };
        self.f().flow = some;
        let x = if self.never_runs() {
            self.no_parts(e.span())
        } else {
            self.given_part(given, want)?
        };
        let after = std::mem::replace(&mut self.f().flow, none);
        self.join_flow(after);
        let ty = x.ty.clone().or_null();
        let (x, none) = (
            self.convert(x, &ty),
            Expr::new(Kind::Null, ty.clone(), e.span()),
        );
        let (a, b) = if when { (x, none) } else { (none, x) };
        Ok(Expr::new(Kind::Pick(Box::new([test, a, b])), ty, e.span()))
    }

    fn given_part(&mut self, e: &'s Expression<'s>, want: Option<&Ty>) -> C<Expr> {
        let o = match unparen(e) {
            Expression::ObjectExpression(o) => o,
            Expression::NullLiteral(n) => return Ok(self.no_parts(n.span)),
            _ => return self.spread_value(e, want),
        };
        let plain = |st: usize| {
            let def = &self.t.structs[st];
            def.shape == Shape::Object && def.own.is_none() && def.cls.is_none()
        };
        match want.map(Ty::there) {
            Some(t @ Ty::Struct(st, _)) if plain(*st) => self.shown_object(o, t),
            _ => self.expr(e, None),
        }
    }

    fn no_parts(&mut self, span: Span) -> Expr {
        let none = Ty::Struct(self.inline_struct(Fields::default()), Ro::Mut);
        Expr::new(Kind::Null, none.or_null(), span)
    }
}
