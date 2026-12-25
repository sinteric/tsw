use oxc_span::Span;

use crate::ir::{Expr, Kind, Lib, StrOp};
use crate::types::Ty;

use super::calls::Counted;
use super::{C, Check, fail};

const STRING_METHODS: &str = "includes, startsWith, endsWith, indexOf, slice, trim, trimStart, trimEnd, split, padStart, padEnd, repeat, toLowerCase, toUpperCase";

fn method_of(method: &str) -> Option<(StrOp, &'static [Ty], usize, Ty)> {
    const TEXT: &[Ty] = &[Ty::Str];
    const COUNT: &[Ty] = &[Ty::I64];
    Some(match method {
        "includes" => (StrOp::Includes, TEXT, 1, Ty::Bool),
        "startsWith" => (StrOp::StartsWith, TEXT, 1, Ty::Bool),
        "endsWith" => (StrOp::EndsWith, TEXT, 1, Ty::Bool),
        "indexOf" => (StrOp::IndexOf, TEXT, 1, Ty::I64),
        "slice" => (StrOp::Slice, &[Ty::I64, Ty::I64], 0, Ty::Str),
        "trim" => (StrOp::Trim, &[], 0, Ty::Str),
        "trimStart" => (StrOp::TrimStart, &[], 0, Ty::Str),
        "trimEnd" => (StrOp::TrimEnd, &[], 0, Ty::Str),
        "split" => (StrOp::Split, TEXT, 1, Ty::arr(Ty::Str)),
        "padStart" => (StrOp::PadStart, &[Ty::I64, Ty::Str], 1, Ty::Str),
        "padEnd" => (StrOp::PadEnd, &[Ty::I64, Ty::Str], 1, Ty::Str),
        "repeat" => (StrOp::Repeat, COUNT, 1, Ty::Str),
        "toLowerCase" => (StrOp::Lower, &[], 0, Ty::Str),
        "toUpperCase" => (StrOp::Upper, &[], 0, Ty::Str),
        _ => return None,
    })
}

fn no_string_method<T>(method: &str, span: Span) -> C<T> {
    match method {
        "localeCompare" => fail(
            span,
            "compare-strings-with-operators",
            "localeCompare orders text by the language settings of the machine it runs on, so two machines can disagree: compare with `<`, `a < b ? -1 : a > b ? 1 : 0`",
        ),
        "toLocaleLowerCase" | "toLocaleUpperCase" => fail(
            span,
            "change-case-without-locale",
            format!(
                "{method} changes case by the language settings of the machine it runs on, so two machines can disagree: use `{}`",
                if method == "toLocaleLowerCase" {
                    "toLowerCase"
                } else {
                    "toUpperCase"
                }
            ),
        ),
        _ => fail(
            span,
            "known-method",
            format!("string has no method `{method}`; strings have {STRING_METHODS}"),
        ),
    }
}

impl<'s> Check<'s> {
    pub(crate) fn counted_args(
        &mut self,
        method: &str,
        args: Counted<'_, 's>,
        want: &[Ty],
        least: usize,
        span: Span,
    ) -> C<Vec<Expr>> {
        if args.len() < least || args.len() > want.len() {
            let shown: Vec<String> = want.iter().map(|t| self.name(t)).collect();
            let count = if least == want.len() {
                format!("{least}")
            } else {
                format!("{least} to {}", want.len())
            };
            return fail(
                span,
                "argument-count",
                format!("{method} takes {count} argument(s): {}", shown.join(", ")),
            );
        }
        args.iter()
            .zip(want)
            .map(|(a, t)| self.expr_as(a, t))
            .collect()
    }

    pub(crate) fn string_method(
        &mut self,
        on: Expr,
        method: &str,
        args: Counted<'_, 's>,
        span: Span,
    ) -> C<Expr> {
        let Some((op, want, least, ret)) = method_of(method) else {
            return no_string_method(method, span);
        };
        let rest = self.counted_args(method, args, want, least, span)?;
        let out = std::iter::once(on).chain(rest).collect();
        Ok(Expr::new(Kind::Lib(Lib::Text(op), out), ret, span))
    }
}
