use oxc_ast::ast::{Expression, ExpressionStatement, LogicalOperator, NewExpression};
use oxc_span::{GetSpan, Span};

use crate::ir::Expr;
use crate::syntax::unparen;

use super::{C, Check, fail, fail_fix};

pub(super) const RULE: &str = "statement-does-something";

impl<'s> Check<'s> {
    pub(super) fn chooses(&self, s: &ExpressionStatement<'s>) -> C<()> {
        let part = |e: &Expression<'_>| self.text(unparen(e).span());
        let (sign, new) = match unparen(&s.expression) {
            Expression::LogicalExpression(l) if l.operator == LogicalOperator::And => {
                let new = format!("if ({}) {};", part(&l.left), part(&l.right));
                ("&&", new)
            }
            Expression::LogicalExpression(l) if l.operator == LogicalOperator::Or => {
                let new = format!("if (!({})) {};", part(&l.left), part(&l.right));
                ("||", new)
            }
            Expression::ConditionalExpression(c) => {
                let (yes, no) = (part(&c.consequent), part(&c.alternate));
                let new = format!("if ({}) {yes}; else {no};", part(&c.test));
                ("?:", new)
            }
            _ => return Ok(()),
        };
        let after = self.src[s.span.end as usize..].trim_start();
        let fix = (!after.starts_with("else")).then(|| (s.span, new.clone()));
        fail_fix(
            s.expression.span(),
            RULE,
            format!(
                "`{sign}` gives a value, and nothing uses it: to run one part or another, write `{new}`"
            ),
            fix,
        )
    }

    pub(super) fn made_alone(
        &mut self,
        n: &'s NewExpression<'s>,
        e: &'s Expression<'s>,
    ) -> C<Expr> {
        let x = self.expr(e, None)?;
        if self.t.error_class(&x.ty).is_some() {
            return fail_fix(
                n.span,
                RULE,
                "an error that nothing throws does nothing: write `throw` before it",
                Some((Span::empty(n.span.start), "throw ".to_owned())),
            );
        }
        match self.t.class_of(&x.ty) {
            Some(_) => Ok(x),
            None => alone(n.span),
        }
    }
}

pub(super) fn alone<T>(span: Span) -> C<T> {
    fail(span, RULE, "this expression does nothing as a statement")
}
