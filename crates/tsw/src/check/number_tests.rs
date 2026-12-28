use oxc_ast::ast::{CallExpression, Expression};
use oxc_span::{GetSpan, Span};

use crate::syntax::unparen;
use crate::types::Ty;

use super::members::{not_null, nothing};
use super::{C, Check, fail_fix};

const TESTS: [&str; 4] = ["isFinite", "isInteger", "isNaN", "isSafeInteger"];
const PARSED: [&str; 2] = ["parseF64", "parseI64"];

pub(crate) fn is_plain(e: &Expression<'_>) -> bool {
    match unparen(e) {
        Expression::Identifier(_) | Expression::ThisExpression(_) => true,
        Expression::StaticMemberExpression(m) => is_plain(&m.object),
        _ => false,
    }
}

impl<'s> Check<'s> {
    fn read_from_text(&self, e: &'s Expression<'s>) -> bool {
        let Expression::CallExpression(c) = self.value_written(e) else {
            return false;
        };
        matches!(&c.callee, Expression::Identifier(id) if PARSED.contains(&id.name.as_str()))
            && !self.set_again(e)
    }

    fn set_again(&self, e: &'s Expression<'s>) -> bool {
        let Expression::Identifier(id) = unparen(e) else {
            return false;
        };
        let mut uses = self
            .symbol(id)
            .into_iter()
            .flat_map(|sym| self.scoping.get_resolved_references(sym));
        uses.any(oxc_semantic::Reference::is_write)
    }

    pub(crate) fn tests_a_number(
        &self,
        c: &'s CallExpression<'s>,
        name: &str,
        x: &'s Expression<'s>,
        got: &Ty,
    ) -> C<()> {
        let missing = matches!(got, Ty::Null(..)) && got.there().num().is_some();
        if !TESTS.contains(&name) || !missing || self.say_there(x.span()).is_some() {
            return Ok(());
        }
        let there = not_null(got);
        let missing = there.replacen('!', "=", 1);
        let before = self.src[..c.span.start as usize].trim_end();
        let not = before.ends_with('!');
        let start = if not {
            before.len() as u32 - 1
        } else {
            c.span.start
        };
        let (value, call) = (self.text(x.span()), self.text(c.span));
        let (says, text) = if name == "isNaN" && self.read_from_text(x) {
            let test = if not { there } else { &missing };
            (
                "text that is no number gives `null` here, not `NaN`",
                format!("{value} {test}"),
            )
        } else if !is_plain(x) {
            let at = (x.span().end - c.span.start) as usize;
            let not = if not { "!" } else { "" };
            (
                "a missing value is no number",
                format!("{not}{} ?? NaN{}", &call[..at], &call[at..]),
            )
        } else if not {
            (
                "a missing value is no number",
                format!("({value} {missing} || !{call})"),
            )
        } else {
            (
                "a missing value is no number",
                format!("({value} {there} && {call})"),
            )
        };
        fail_fix(
            x.span(),
            "index-is-nullable",
            format!(
                "`Number.{name}` tests a number, and this is {}, which may be {}: {says}, so write `{text}`",
                self.name(got),
                nothing(got)
            ),
            Some((Span::new(start, c.span.end), text)),
        )
    }
}
