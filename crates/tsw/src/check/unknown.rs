use oxc_ast::ast::Expression;
use oxc_span::{GetSpan, Span};

use crate::ir::Expr;
use crate::mixes::{Sort, unfolded};
use crate::types::{Nil, Ro, Seal, Ty};

use crate::syntax::unparen;

use super::flow::Fact;
use super::json::json_text;
use super::{C, Check, RECORD, fail, fail_fix};

pub(crate) const RULE: &str = "unknown-holds-data";
const OF_ERRORS: [&str; 3] = ["message", "stack", "cause"];
const TAKES: &str = "`unknown` takes a value that can be told apart later while the program runs";
const KEEP_FUNCTION: &str = "keep it in a place with the type of the function";
const SHOWN_RECORD: &str = "Readonly<Record<string, unknown>>";

pub(crate) fn is_unknown(t: &Ty) -> bool {
    *t.there() == Ty::Unknown
}

fn is_any_list(t: &Ty) -> bool {
    matches!(t, Ty::Array(el, ..) if **el == Ty::Unknown)
}

pub(crate) fn holds_original(t: &Ty) -> bool {
    matches!(t.there(), Ty::Unknown | Ty::NullLit) || is_any_list(t.there())
}

impl<'s> Check<'s> {
    pub(crate) fn meant_unknown(&mut self, e: &Expression<'_>, want: &Ty) -> C<Option<Ty>> {
        Ok(match e {
            Expression::ParenthesizedExpression(_)
            | Expression::ConditionalExpression(_)
            | Expression::LogicalExpression(_)
            | Expression::TSNonNullExpression(_) => Some(want.clone()),
            Expression::ObjectExpression(o) => {
                Some(self.record_type(Ty::Str, Ty::Unknown, o.span)?)
            }
            Expression::ArrayExpression(_) => Some(Ty::arr(Ty::Unknown)),
            _ => None,
        })
    }

    pub(crate) fn goes_in_unknown(&self, got: &Expr, want: &Ty, span: Span) -> C<()> {
        let t = &got.ty;
        let whole = unfolded(want);
        let nil = |n: Nil| whole.nil().is_some_and(|m| n.fits(m));
        if t.nil().is_none_or(nil)
            && (matches!(t.there(), Ty::NullLit | Ty::Unknown)
                || self.told_from(got).is_some()
                || self.part_taking(got, whole.there()).is_some()
                || self.t.assignable(t.there(), whole.there()))
        {
            return Ok(());
        }
        if !t.nil().is_none_or(nil) {
            return fail(
                span,
                super::equal::MISSING,
                format!(
                    "expected unknown, got {}: a value that is missing is `undefined`, not `null`: write `{} ?? null`",
                    self.name(t),
                    self.text(span)
                ),
            );
        }
        fail(
            span,
            RULE,
            format!(
                "{TAKES}, and {} is not one: {}",
                self.name(t),
                self.told_instead(t.there(), self.text(span))
            ),
        )
    }

    pub(crate) fn function_kept<T>(&self, span: Span) -> C<T> {
        fail(
            span,
            RULE,
            format!("{TAKES}, and a function is not one: {KEEP_FUNCTION}"),
        )
    }

    fn told_instead(&self, t: &Ty, text: &str) -> String {
        match self.t.sort(t) {
            Some(Sort::List) if self.t.tuple(t).is_none() => match t {
                Ty::Array(el, ..) if self.t.assignable(el, &Ty::Unknown) => {
                    format!("copy the list, `[...{text}]`")
                }
                _ => format!(
                    "make a list of what each element holds, `{text}.map((x): unknown => ({{ ... }}))`"
                ),
            },
            Some(Sort::List) => format!("make a list, `[{text}[0], {text}[1]]`"),
            Some(Sort::Function) => KEEP_FUNCTION.to_owned(),
            Some(Sort::Handle) => "keep what the host gave in a place with its own type".to_owned(),
            Some(Sort::Rigid(_)) => {
                "it may be any type, so give the place the type `T` too".to_owned()
            }
            Some(Sort::Object) => self.object_instead(t, text),
            _ if *t == Ty::Places => "convert it, `toI64(n)`".to_owned(),
            _ => "give the place the type that it is".to_owned(),
        }
    }

    fn object_instead(&self, t: &Ty, text: &str) -> String {
        if let Some(own) = self.t.own(t) {
            return match own.family() {
                "Map" => format!("make an object of it, `{{ ...Object.fromEntries({text}) }}`"),
                "Record" | "Partial" | "Keyed" => format!("copy it, `{{ ...{text} }}`"),
                "Set" => format!("make a list of it, `[...{text}]`"),
                _ => "give the place the type that it is".to_owned(),
            };
        }
        if self.t.class_in(t).is_some() {
            return match t.readonly() {
                true => "it is readonly here, and what comes out of an `unknown` may change".to_owned(),
                false => "its class has type parameters, which no test finds again: give the place its type".to_owned(),
            };
        }
        "write a literal with the fields to keep, `{ name: x.name }`, in its place, or give the place its type"
            .to_owned()
    }

    pub(crate) fn unknown_as(&self, want: &Ty, text: &str) -> String {
        let how = match want.there() {
            Ty::Str | Ty::Lits(_) | Ty::Forms(_) => format!("test `typeof {text} === \"string\"`"),
            Ty::Num(n) if !n.is_float() => {
                format!(
                    "test `typeof {text} === \"number\"`, and convert it, `{}({text})`",
                    n.conv()
                )
            }
            Ty::Num(_) | Ty::Nums(..) => format!("test `typeof {text} === \"number\"`"),
            Ty::Bool | Ty::Is(_) => format!("test `typeof {text} === \"boolean\"`"),
            Ty::Dec => format!("write `{text} as decimal`"),
            Ty::Array(el, ..) if **el == Ty::Unknown => {
                format!("test `Array.isArray({text})`, which gives a `readonly unknown[]`")
            }
            t if self.t.told_list(&Ty::Unknown, t).is_some() => {
                let list = self.name(&t.deep());
                return format!(
                    ": say what its parts are, `{text} as {list}`, which stops the program when one is no such value, or ask a function that gives `value is {list}` first"
                );
            }
            t if self
                .t
                .record(t)
                .is_some_and(|own| own.args[1] == Ty::Unknown) =>
            {
                format!("write `{text} as {SHOWN_RECORD}`")
            }
            t if self.t.assignable(&t.told(), &Ty::Made) => match self.t.members(t)[..] {
                [st] => format!(
                    "test `{text} instanceof {}`",
                    self.name(&Ty::Struct(st, Ro::Mut))
                ),
                _ => format!("test `{text} instanceof ...`"),
            },
            Ty::Array(el, ..) if el.there().int().is_some() => {
                let list = Ty::Array(Box::new(Ty::F64.or(el.nil())), Seal::Read, None);
                return format!(
                    ": a number in an `unknown` is an `f64`: write `{}`",
                    self.name(&list)
                );
            }
            Ty::Mix(all)
                if all
                    .iter()
                    .any(|t| self.t.told_list(&Ty::Unknown, t).is_some()) =>
            {
                return ": ask for the list and for the other kinds one by one".to_owned();
            }
            t => {
                return format!(
                    ": no test tells that every part of it is {0}. JSON text is read as that type with `parseJson<{0}>(text)`",
                    self.name(t)
                );
            }
        };
        format!(": {how} first")
    }

    pub(crate) fn only_read(&self, want: &Ty, to: Span) -> C<()> {
        let there = want.there();
        let list = is_any_list(there) || self.t.told_list(&Ty::Unknown, there).is_some();
        let record = self.t.record(there);
        let record = record.is_some_and(|own| own.kind == RECORD && own.args[1] == Ty::Unknown);
        if (list || record) && !there.readonly() {
            let text = self.text(to);
            let write = match list {
                true if text.starts_with("Array<") => format!("Readonly{text}"),
                true => format!("readonly {text}"),
                false => format!("Readonly<{text}>"),
            };
            let write = match want.nil() {
                None => write,
                Some(_) => self.name(&match there {
                    Ty::Struct(st, _) => Ty::Struct(*st, Ro::Deep).or(want.nil()),
                    t => t.deep().or(want.nil()),
                }),
            };
            return fail_fix(
                to,
                "readonly-value",
                format!(
                    "what is inside an `unknown` may be used elsewhere with another type, so it is only read: write `{write}`"
                ),
                Some((to, write)),
            );
        }
        Ok(())
    }

    fn told_from_unknown(&self, want: &Ty, text: &str) -> String {
        match want.int() {
            Some(n) => format!(
                ": a number in an `unknown` is an `f64`: write `{}({text} as number)`",
                n.conv(),
            ),
            None => self.unknown_as(want, text),
        }
    }

    pub(crate) fn guard_unknown(&self, name: &str, want: &Ty, (at, to): (Span, Span)) -> C<()> {
        self.only_read(want, to)?;
        fail(
            at,
            RULE,
            format!(
                "a guard cannot tell that an `unknown` is {}{}",
                self.name(want),
                self.told_from_unknown(want, name)
            ),
        )
    }

    pub(crate) fn cast_unknown(&self, x: &Expr, want: &Ty, (at, to): (Span, Span)) -> C<()> {
        self.only_read(want, to)?;
        let how = self.told_from_unknown(want, self.text(at));
        fail(
            at,
            RULE,
            format!(
                "`as` cannot tell that {} is {}{how}",
                self.name(&x.ty),
                self.name(want)
            ),
        )
    }

    pub(crate) fn unknown_member<T>(&self, name: &str, span: Span) -> C<T> {
        let text = self.text(span);
        let on = text.strip_suffix(name).and_then(|on| on.strip_suffix('.'));
        let on = on.map_or("x", |on| on.strip_suffix('?').unwrap_or(on));
        if name == "length" || self.library_fn("Array", name).is_some() {
            return self.one_part_first(&Ty::Unknown, Span::sized(span.start, on.len() as u32));
        }
        if !OF_ERRORS.contains(&name) {
            return self.unknown_field(on, &json_text(name), span);
        }
        fail(
            span,
            "caught-is-unknown",
            format!(
                "`unknown` has no `{name}`: test `{on} instanceof Error` first, or write it as text, `${{{on}}}`"
            ),
        )
    }

    pub(crate) fn unknown_key<T>(&self, on: &str, key: &Expression<'_>, span: Span) -> C<T> {
        if let Expression::NumericLiteral(_) = unparen(key) {
            return self.unknown_as_list(on, span);
        }
        self.unknown_field(on, self.text(key.span()), span)
    }

    pub(crate) fn unknown_as_list<T>(&self, on: &str, span: Span) -> C<T> {
        fail(
            span,
            super::parts::RULE,
            format!("unknown may be of several kinds here: test `Array.isArray({on})` first"),
        )
    }

    pub(crate) fn unknown_spread<T>(&self, span: Span) -> C<T> {
        let text = self.text(span);
        fail(
            span,
            RULE,
            format!(
                "`unknown` may hold anything, so none of its fields is known: spread it as an object, `...({text} as {SHOWN_RECORD})`"
            ),
        )
    }

    fn unknown_field<T>(&self, on: &str, key: &str, span: Span) -> C<T> {
        fail(
            span,
            RULE,
            format!(
                "`unknown` may hold anything, so none of its fields is known: an object made by a literal or from JSON is read with `({on} as {SHOWN_RECORD})[{key}]`, and one of a class after `{on} instanceof ...`"
            ),
        )
    }

    pub(crate) fn unknown_whole(&self, f: &Fact) -> bool {
        unfolded(&f.ty).there() == &crate::mixes::every_kind()
    }
}
