use oxc_ast::ast::{CallExpression, Expression, StaticMemberExpression};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind, Lib, StrOp};
use crate::types::Ty;

use super::calls::{Counted, is_fn};
use super::numbers::int_literal;
use super::rest::Args;
use super::{C, Check, fail, fail_fix};
use crate::known::Value;
use crate::syntax::unparen;

const STRING_METHODS: &str = "at, charAt, charCodeAt, codePointAt, concat, endsWith, includes, indexOf, lastIndexOf, localeCompare, padEnd, padStart, repeat, replace, replaceAll, slice, split, startsWith, toLowerCase, toUpperCase, trim, trimEnd and trimStart";
const COMMANDS: [&str; 4] = ["$$", "$&", "$`", "$'"];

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

fn one_order<T>(c: &CallExpression<'_>) -> C<T> {
    let rest = Span::new(
        c.arguments[0].span().end,
        c.arguments[c.arguments.len() - 1].span().end,
    );
    let says = "localeCompare has one order, the same for every language and on every machine, so it takes the other text and nothing else";
    if c.arguments.len() > 2 {
        let says =
            format!("{says}; to leave out upper and lower case, compare what toLowerCase gives");
        return fail(rest, "one-text-order", says);
    }
    fail_fix(rest, "one-text-order", says, Some((rest, String::new())))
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
            .map(|(a, t)| {
                if *t == Ty::I64 {
                    self.place_as(a)
                } else {
                    self.expr_as(a, t)
                }
            })
            .collect()
    }

    pub(crate) fn string_method(
        &mut self,
        (on, m): (Expr, &'s StaticMemberExpression<'s>),
        c: &'s CallExpression<'s>,
        args: &Args<'s>,
        exp: Option<&Ty>,
    ) -> C<Expr> {
        let on = match self.pattern_call(on, m, c, args)? {
            Ok(found) => return Ok(found),
            Err(on) => on,
        };
        let (method, span) = (m.property.name.as_str(), c.span);
        let form = match (method, args.plain.len()) {
            ("includes" | "indexOf" | "startsWith" | "endsWith", 2) => "$from",
            ("split", 2) => "$limit",
            ("replace" | "replaceAll", _) if self.put_as_is(args.counted()?)? => "$text",
            ("localeCompare", 2..) => return one_order(c),
            ("substring" | "substr", _) => return self.use_slice(m, args.counted()?),
            _ => "",
        };
        if (!form.is_empty() || method_of(method).is_none())
            && let Some(name) = self.library_fn("String", &format!("{method}{form}"))
        {
            if method == "charCodeAt" {
                self.assumed_there.insert(span);
            }
            return self.library_named(name, (on, m), c, args, exp);
        }
        let args = args.counted()?;
        let Some((op, want, least, ret)) = method_of(method) else {
            return no_string_method(method, span);
        };
        let rest = self.counted_args(method, args, want, least, span)?;
        let out = std::iter::once(on).chain(rest).collect();
        Ok(Expr::new(Kind::Lib(Lib::Text(op), out), ret, span))
    }

    fn put_as_is(&mut self, args: Counted<'_, 's>) -> C<bool> {
        let [_, to] = args else {
            return Ok(true);
        };
        match unparen(to) {
            Expression::ArrowFunctionExpression(_) => return Ok(false),
            Expression::TemplateLiteral(t) => {
                for q in &t.quasis {
                    no_command(
                        q.value
                            .cooked
                            .as_ref()
                            .and_then(|t| t.as_str())
                            .unwrap_or(""),
                        q.span,
                        None,
                    )?;
                }
                return Ok(true);
            }
            _ => {}
        }
        let Some(x) = self.tried(|s| s.expr(to, None)) else {
            return Ok(true);
        };
        for v in x.known.iter().flat_map(|k| k.vals.iter()) {
            if let Value::Str(t) = v {
                let written = matches!(unparen(to), Expression::StringLiteral(_));
                no_command(t, to.span(), written.then(|| self.text(to.span())))?;
            }
        }
        Ok(!is_fn(&x.ty))
    }

    fn use_slice<T>(&self, m: &'s StaticMemberExpression<'s>, args: Counted<'_, 's>) -> C<T> {
        let method = m.property.name.as_str();
        let fix = match (method, args) {
            ("substring", _) | (_, [_]) => Some((m.property.span, "slice".to_owned())),
            (_, [from, n]) => {
                let (from_text, n) = (self.text(from.span()), self.text(n.span()));
                let to = if int_literal(from) == Some(0.0) {
                    n.to_owned()
                } else {
                    format!("{from_text} + {n}")
                };
                let whole = Span::new(m.property.span.start, args[1].span().end);
                Some((whole, format!("slice({from_text}, {to}")))
            }
            _ => None,
        };
        fail_fix(
            m.span,
            "slice-takes-parts",
            format!(
                "`slice(start, end)` is the one way to take a part of a string: `{method}` swaps, counts or cuts its two numbers in a way of its own"
            ),
            fix,
        )
    }
}

fn no_command(text: &str, span: Span, written: Option<&str>) -> C<()> {
    let Some(command) = COMMANDS.into_iter().find(|c| text.contains(c)) else {
        return Ok(());
    };
    let fix = written
        .filter(|_| command == "$$")
        .map(|t| (span, t.replace("$$", "$")));
    fail_fix(
        span,
        "replacement-as-written",
        format!(
            "the new text goes in as it is written, and JavaScript would read `{command}` in it as a command: write `$` for a `$`, or pass a function that gives the text, `(found) => ...`"
        ),
        fix,
    )
}
