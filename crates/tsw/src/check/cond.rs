use oxc_ast::ast::{
    BinaryExpression, BinaryOperator as B, Expression, LogicalExpression, LogicalOperator,
    StaticMemberExpression, StringLiteral, UnaryExpression, UnaryOperator,
};
use oxc_span::GetSpan;

use crate::ir::{Expr, Kind};
use crate::syntax::unparen;
use crate::types::Ty;

use super::chain::is_eq;
use super::expr::peel;
use super::flow::Flow;
use super::{C, Check, fail};

type Test = (Expr, Flow, Flow);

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

impl<'s> Check<'s> {
    pub(crate) fn cond(&mut self, e: &'s Expression<'s>) -> C<Test> {
        let start = self.fr().flow.clone();
        let r = self.cond_in(e);
        if r.is_err() {
            self.f().flow = start;
        }
        r
    }

    fn cond_in(&mut self, e: &'s Expression<'s>) -> C<Test> {
        match unparen(e) {
            Expression::LogicalExpression(l) if l.operator != LogicalOperator::Coalesce => {
                return self.both(l);
            }
            Expression::UnaryExpression(u) if u.operator == UnaryOperator::LogicalNot => {
                return self.not_test(u);
            }
            Expression::BinaryExpression(b) if is_eq(b.operator) => {
                if let Some(t) = self.eq_test(b)? {
                    return Ok(t);
                }
                let x = self.plain_binary(b, None)?;
                return Ok(self.either(x));
            }
            Expression::BooleanLiteral(b) => {
                let x = Expr::new(Kind::Bool(b.value), Ty::Bool, b.span);
                let flow = self.fr().flow.clone();
                return Ok(if b.value {
                    (x, flow, Flow::dead())
                } else {
                    (x, Flow::dead(), flow)
                });
            }
            _ => {}
        }
        let x = self.expr(e, Some(&Ty::Bool))?;
        if x.ty != Ty::Bool {
            return fail(
                e.span(),
                "boolean-conditions",
                format!(
                    "condition must be boolean, got {} (no truthiness)",
                    self.name(&x.ty)
                ),
            );
        }
        Ok(self.either(x))
    }

    fn either(&self, x: Expr) -> Test {
        let flow = self.fr().flow.clone();
        (x, flow.clone(), flow)
    }

    pub(crate) fn not_test(&mut self, u: &'s UnaryExpression<'s>) -> C<Test> {
        let (x, yes, no) = self.cond(&u.argument)?;
        Ok((Expr::new(Kind::Not(Box::new(x)), Ty::Bool, u.span), no, yes))
    }

    pub(crate) fn both(&mut self, l: &'s LogicalExpression<'s>) -> C<Test> {
        let and = l.operator == LogicalOperator::And;
        let mut rights = vec![&l.right];
        let mut first = &l.left;
        while let Expression::LogicalExpression(c) = first
            && c.operator == l.operator
        {
            rights.push(&c.right);
            first = &c.left;
        }
        let (x, yes, no) = self.cond(first)?;
        let mut parts = vec![x];
        let (mut go, mut out) = if and { (yes, no) } else { (no, yes) };
        for r in rights.into_iter().rev() {
            self.f().flow = go;
            let (x, yes, no) = self.cond(r)?;
            parts.push(x);
            let (next, left) = if and { (yes, no) } else { (no, yes) };
            go = next;
            out = self.join(out, left);
        }
        Ok(if and {
            (Expr::new(Kind::All(parts), Ty::Bool, l.span), go, out)
        } else {
            (Expr::new(Kind::Any(parts), Ty::Bool, l.span), out, go)
        })
    }

    pub(crate) fn eq_test(&mut self, b: &'s BinaryExpression<'s>) -> C<Option<Test>> {
        if let Some((m, s)) = kind_pair(b) {
            return self.kind_test(b, m, s).map(Some);
        }
        let null = |e| matches!(unparen(e), Expression::NullLiteral(_));
        let side = match (null(&b.left), null(&b.right)) {
            (false, false) => return Ok(None),
            (true, _) => &b.right,
            _ => &b.left,
        };
        let x = peel(self.expr(side, None)?);
        let Ty::Null(t) = x.ty.clone() else {
            return fail(
                b.span,
                "never-null",
                format!(
                    "{} is never null; this test is always the same",
                    self.name(&x.ty)
                ),
            );
        };
        let null = self.fr().flow.clone();
        let mut some = null.clone();
        if let Some(p) = self.path_of(side)? {
            some.learn(&p, *t);
        }
        let equal = b.operator == B::StrictEquality;
        let x = Expr::new(Kind::IsNull(Box::new(x), equal), Ty::Bool, b.span);
        Ok(Some(if equal {
            (x, null, some)
        } else {
            (x, some, null)
        }))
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
            let x = self.pair(b, l, r)?;
            return Ok(self.either(x));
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
            is.learn(&p, Ty::Variant(u, v, r));
            not.learn(&p, self.t.of_cases(u, &rest, r));
        }
        let equal = b.operator == B::StrictEquality;
        let x = Expr::new(Kind::HasTag(Box::new(on), v, equal), Ty::Bool, b.span);
        Ok(if equal { (x, is, not) } else { (x, not, is) })
    }
}
