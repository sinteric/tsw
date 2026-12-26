use oxc_ast::ast::{Argument, CallExpression, Expression, NewExpression, StaticMemberExpression};
use oxc_span::{GetSpan, Span};

use crate::ir::Expr;
use crate::syntax::{ident_of, unparen};
use crate::types::{Num, Ty};

use super::{C, Check, fail_fix};

const RULE: &str = "bytes-are-lists";
const ENCODER: &str = "TextEncoder";
const DECODER: &str = "TextDecoder";

fn list_of(name: &str) -> Option<&'static str> {
    Some(match name {
        "Int8Array" => "i8",
        "Uint8Array" | "Uint8ClampedArray" => "u8",
        "Int16Array" => "i16",
        "Uint16Array" => "u16",
        "Int32Array" => "i32",
        "Uint32Array" => "u32",
        "BigInt64Array" => "i64",
        "BigUint64Array" => "u64",
        "Float32Array" => "f32",
        "Float64Array" => "f64",
        _ => return None,
    })
}

fn reason(name: &str) -> Option<String> {
    if let Some(of) = list_of(name) {
        return Some(format!(
            "a list with a number type is kept as tightly as `{name}`: use `{of}[]`"
        ));
    }
    let how = match name {
        ENCODER => "the bytes of a text are `toUtf8(text)`, a `u8[]`",
        DECODER => {
            "the text in a `u8[]` is `parseUtf8(bytes)`, which reads UTF-8 and gives `null` when the bytes are something else"
        }
        "btoa" => {
            "`btoa` takes only a few letters: `toBase64(toUtf8(text))` writes any text as base64"
        }
        "atob" => {
            "`parseBase64(text)` gives the bytes, or `null` when it is not base64, and `parseUtf8(bytes)` their text"
        }
        "Buffer" | "ArrayBuffer" | "DataView" | "Blob" => {
            "bytes are a `u8[]`: `toUtf8` and `parseUtf8` go between bytes and text, `toBase64` and `parseBase64` between bytes and base64"
        }
        _ => return None,
    };
    Some(how.to_owned())
}

fn reads_utf8(args: &[Argument<'_>]) -> bool {
    match args.first().map(Argument::as_expression) {
        None => true,
        Some(Some(Expression::StringLiteral(label))) => label
            .value
            .as_str()
            .is_some_and(|l| l.eq_ignore_ascii_case("UTF-8") || l.eq_ignore_ascii_case("utf8")),
        Some(_) => false,
    }
}

impl<'s> Check<'s> {
    fn js_bytes(&mut self, e: &'s Expression<'s>) -> C<Option<(&'s str, String)>> {
        let Some((name, why)) = ident_of(e).and_then(|n| Some((n, reason(n)?))) else {
            return Ok(None);
        };
        let Expression::Identifier(id) = unparen(e) else {
            return Ok(None);
        };
        Ok((self.free_name(name) && !self.hidden(id)?).then_some((name, why)))
    }

    fn arguments_text(&self, c: &CallExpression<'_>) -> Option<&'s str> {
        let (first, last) = (c.arguments.first()?, c.arguments.last()?);
        Some(self.text(Span::new(first.span().start, last.span().end)))
    }

    pub(crate) fn js_bytes_type<T>(&self, name: &str, span: Span) -> Option<C<T>> {
        let why = reason(name)?;
        let fix = list_of(name).map(|of| (span, format!("{of}[]")));
        Some(fail_fix(span, RULE, why, fix))
    }

    pub(crate) fn js_bytes_called(&mut self, c: &'s CallExpression<'s>) -> C<()> {
        let Some((name, why)) = self.js_bytes(&c.callee)? else {
            return Ok(());
        };
        let given = self.arguments_text(c).filter(|_| c.arguments.len() == 1);
        let fix = given.and_then(|x| match name {
            "btoa" => Some(format!("toBase64(toUtf8({x}))")),
            "atob" => Some(format!("parseBase64({x})")),
            _ => None,
        });
        fail_fix(c.span, RULE, why, fix.map(|f| (c.span, f)))
    }

    pub(crate) fn js_bytes_made(&mut self, x: &'s NewExpression<'s>) -> C<()> {
        let Some((name, why)) = self.js_bytes(&x.callee)? else {
            return Ok(());
        };
        let fix = match (list_of(name), &x.arguments[..]) {
            (Some(of), []) => Some(format!("new Array<{of}>(0).fill(0)")),
            (Some(of), [n]) if matches!(n.as_expression(), Some(Expression::NumericLiteral(_))) => {
                Some(format!("new Array<{of}>({}).fill(0)", self.text(n.span())))
            }
            _ => None,
        };
        fail_fix(x.span, RULE, why, fix.map(|f| (x.span, f)))
    }

    pub(crate) fn js_bytes_method(
        &mut self,
        c: &'s CallExpression<'s>,
        m: &'s StaticMemberExpression<'s>,
    ) -> C<()> {
        let method = m.property.name.as_str();
        let (made, on) = match unparen(&m.object) {
            Expression::NewExpression(x) => (reads_utf8(&x.arguments), &x.callee),
            e => (false, e),
        };
        let Some((name, why)) = self.js_bytes(on)? else {
            return Ok(());
        };
        let ours = match (made, name, method) {
            (true, ENCODER, "encode") => Some("toUtf8"),
            (true, DECODER, "decode") => Some("parseUtf8"),
            (false, "Uint8Array", "fromBase64") => Some("parseBase64"),
            _ => None,
        };
        let given = self.arguments_text(c).filter(|_| c.arguments.len() == 1);
        let fix = ours.zip(given).map(|(f, x)| format!("{f}({x})"));
        fail_fix(c.span, RULE, why, fix.map(|f| (c.span, f)))
    }

    pub(crate) fn js_base64(
        &self,
        on: &Expr,
        m: &'s StaticMemberExpression<'s>,
        c: &'s CallExpression<'s>,
    ) -> C<()> {
        let bytes = matches!(&on.ty, Ty::Array(el, ..) if **el == Ty::Num(Num::U8));
        if !bytes || m.property.name != "toBase64" {
            return Ok(());
        }
        let list = self.text(m.object.span());
        let call = match self.arguments_text(c) {
            Some(how) => format!("toBase64({list}, {how})"),
            None => format!("toBase64({list})"),
        };
        let msg = format!("base64 is written by a function: `{call}`");
        fail_fix(c.span, RULE, msg, Some((c.span, call)))
    }
}
