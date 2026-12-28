use oxc_ast::ast::{
    AssignmentExpression, ChainElement, Expression, LogicalExpression, LogicalOperator,
    UnaryExpression,
};
use oxc_span::{GetSpan, Span};

use crate::ir::Expr;
use crate::known::Value;
use crate::syntax::unparen;
use crate::types::Ty;

use super::assign::Gives;
use super::assign_when::When;
use super::flow::Fact;
use super::members::not_null;
use super::number_tests::is_plain;
use super::{C, Check, fail_fix};

const RULE: &str = "zero-is-not-missing";

#[derive(Clone, Copy)]
pub(crate) enum Ask<'s> {
    There(&'s Expression<'s>),
    Not(&'s UnaryExpression<'s>),
    Or(&'s Expression<'s>, &'s LogicalExpression<'s>),
}

fn counts_items(e: &Expression<'_>) -> bool {
    let member = match unparen(e) {
        Expression::StaticMemberExpression(m) => m,
        Expression::ChainExpression(c) => match &c.expression {
            ChainElement::StaticMemberExpression(m) => m,
            _ => return false,
        },
        _ => return false,
    };
    member.property.name == "length"
}

fn stands_alone(e: &Expression<'_>) -> bool {
    matches!(
        e,
        Expression::Identifier(_)
            | Expression::StaticMemberExpression(_)
            | Expression::ComputedMemberExpression(_)
            | Expression::ChainExpression(_)
            | Expression::CallExpression(_)
            | Expression::ParenthesizedExpression(_)
    )
}

fn trimmed<'s>(e: &'s Expression<'s>) -> Option<(&'s Expression<'s>, &'s str)> {
    let Expression::ChainExpression(c) = unparen(e) else {
        return None;
    };
    let ChainElement::CallExpression(call) = &c.expression else {
        return None;
    };
    let Expression::StaticMemberExpression(m) = &call.callee else {
        return None;
    };
    let name = m.property.name.as_str();
    let trims = matches!(name, "trim" | "trimStart" | "trimEnd");
    (trims && m.optional && !call.optional && is_plain(&m.object)).then_some((&m.object, name))
}

fn empty_of(t: &Ty) -> Option<(&'static str, &'static str)> {
    let Ty::Null(t, _) = t else { return None };
    match &**t {
        Ty::Num(_) => Some(("0", "0")),
        Ty::Str => Some(("empty text", "\"\"")),
        Ty::Lits(_) => Some(("an empty value", "\"\"")),
        _ => None,
    }
}

impl<'s> Check<'s> {
    fn unclear(&self, x: &Expr) -> Option<(&'static str, &'static str)> {
        let (said, empty) = empty_of(&x.ty)?;
        let there = Fact::of(x).not_null();
        let known = self.values(&there).filter(|k| k.sure);
        let always = known.is_some_and(|k| k.vals.iter().all(Value::truthy));
        (!always).then_some((said, empty))
    }

    fn standing(&self, e: &Expression<'_>) -> String {
        let text = self.text(e.span());
        if stands_alone(e) {
            text.to_owned()
        } else {
            format!("({text})")
        }
    }

    pub(crate) fn clear_test(&self, x: &Expr, ask: Ask<'s>) -> C<()> {
        let Some((said, empty)) = self.unclear(x) else {
            return Ok(());
        };
        let there = not_null(&x.ty);
        let (e, at, there, same) = match ask {
            Ask::There(e) => (e, e.span(), there.to_owned(), "!=="),
            Ask::Not(u) => (&u.argument, u.span, there.replacen('!', "=", 1), "==="),
            Ask::Or(e, l) => return self.clear_or(x, (e, l), said, empty),
        };
        let text = self.standing(e);
        let shown = if let Some((on, trim)) = trimmed(e) {
            let on = self.text(on.span());
            let and = if same == "===" { "||" } else { "&&" };
            format!("({on} {there} {and} {on}.{trim}() {same} \"\")")
        } else if counts_items(e) {
            let more = if same == "===" { "===" } else { ">" };
            format!("({text} ?? 0) {more} 0")
        } else {
            format!("{text} {there}")
        };
        let fix = if self.src[..at.start as usize].ends_with('!') {
            format!("({shown})")
        } else {
            shown.clone()
        };
        let other = if counts_items(e) || trimmed(e).is_some() {
            format!("{text} {there}")
        } else {
            format!("({text} ?? {empty}) {same} {empty}")
        };
        fail_fix(
            e.span(),
            RULE,
            format!(
                "this is {}, and a condition would take {said} as missing too: write `{shown}`, or `{other}` if you mean that",
                self.name(&x.ty)
            ),
            Some((at, fix)),
        )
    }

    pub(crate) fn clear_boolean(&self, x: &Expr, at: Span) -> C<()> {
        let Some((said, _)) = self.unclear(x) else {
            return Ok(());
        };
        let there = format!("(x) => x {}", not_null(&x.ty));
        fail_fix(
            at,
            RULE,
            format!(
                "these are {}, and `Boolean` would drop {said} too: write `{there}`",
                self.name(&x.ty)
            ),
            Some((at, there)),
        )
    }

    fn clear_or(
        &self,
        x: &Expr,
        (e, l): (&'s Expression<'s>, &'s LogicalExpression<'s>),
        said: &str,
        empty: &str,
    ) -> C<()> {
        let (left, right) = (self.or_side(&l.left), self.or_side(&l.right));
        let shown = format!("{left} ?? {right}");
        let text = self.standing(e);
        fail_fix(
            e.span(),
            RULE,
            format!(
                "this is {}, and `||` would replace {said} too: write `{shown}`, or `({text} ?? {empty}) || ...` if you mean that",
                self.name(&x.ty)
            ),
            Some((l.span, format!("({shown})"))),
        )
    }

    fn or_side(&self, e: &Expression<'_>) -> String {
        let text = self.text(e.span());
        match e {
            Expression::LogicalExpression(l) if l.operator != LogicalOperator::Coalesce => {
                format!("({text})")
            }
            Expression::ConditionalExpression(_) => format!("({text})"),
            _ => text.to_owned(),
        }
    }

    pub(crate) fn clear_assign(
        &self,
        a: &'s AssignmentExpression<'s>,
        when: When,
        gives: Gives,
        now: &Expr,
    ) -> C<()> {
        let Some((said, _)) = self.unclear(now) else {
            return Ok(());
        };
        let (to, x) = (self.text(a.left.span()), self.text(a.right.span()));
        let there = not_null(&now.ty);
        let shown = match (when, gives) {
            (When::Truthy, Gives::Nothing) => format!("if ({to} {there}) {to} = {x}"),
            (When::Truthy, _) => format!("{to} {there} ? ({to} = {x}) : null"),
            _ => format!("{to} ??= {x}"),
        };
        fail_fix(
            a.left.span(),
            RULE,
            format!(
                "this is {}, and `{}` would take {said} as missing too: write `{shown}`",
                self.name(&now.ty),
                a.operator.as_str()
            ),
            Some((a.span, shown)),
        )
    }
}
