use std::rc::Rc;

use oxc_ast::ast::{
    BinaryExpression, BinaryOperator as B, CallExpression, Expression, NewExpression,
    StaticMemberExpression, TSTypeName,
};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, HostId, Kind, Target};
use crate::library::{DATES, PLAIN_TEXT, PREFIX};
use crate::syntax::{ident_of, unparen};
use crate::types::{Num, Own, Seal, Ty};

use super::equal::Pair;
use super::library::Called;
use super::resolve::Alias;
use super::rest::Args;
use super::{C, Check, fail, fail_fix};

pub(crate) const TEMPORAL: &str = "Temporal";
const LIKE: &str = "Like";
const LIKES: [&str; 7] = [
    "PlainDateLike",
    "PlainTimeLike",
    "PlainDateTimeLike",
    "InstantLike",
    "ZonedDateTimeLike",
    "DurationLike",
    "RelativeLike",
];
const NOW: &str = "Now";
const UNREAD: [(&str, &[&str]); 7] = [
    ("DateFields", &["calendar", "monthCode"]),
    ("DateTimeFields", &["calendar", "monthCode"]),
    ("ZonedFields", &["calendar", "monthCode"]),
    ("RelativeFields", &["calendar", "monthCode", "timeZone"]),
    ("DateParts", &["calendar", "monthCode", "timeZone"]),
    ("DateTimeParts", &["calendar", "monthCode", "timeZone"]),
    ("ZonedParts", &["calendar", "monthCode", "timeZone"]),
];
const RULE: &str = "dates-are-temporal";

fn hidden_part(kind: &str, name: &str) -> bool {
    match kind {
        "PlainDate" | "Duration" => false,
        "ZonedDateTime" => name != "timeZoneId",
        _ => true,
    }
}

fn left_out(name: &str) -> Option<&'static str> {
    Some(match name {
        "PlainYearMonth" => "keep a `Temporal.PlainDate` with day 1 for a month",
        "PlainMonthDay" => "keep the month and the day as two numbers",
        "toLocaleString" => "the host writes a date for a language: give it `x.toString()`",
        "withCalendar" | "calendarId" | "era" | "eraYear" => {
            "every date here is in the ISO calendar"
        }
        "toPlainYearMonth" => "`x.with({ day: 1 })` stands for the month",
        "toPlainMonthDay" => "read `x.month` and `x.day`",
        _ => return None,
    })
}

impl<'s> Check<'s> {
    pub(crate) fn note_dates(&mut self) {
        for (name, alias) in &self.aliases {
            if let (Some(shown), Alias::Made(t @ Ty::Struct(st, _))) =
                (name.strip_prefix(PREFIX), alias)
                && self.t.class_of(t).is_none()
            {
                let def = Rc::make_mut(&mut self.t.structs[*st]);
                def.name = format!("{TEMPORAL}.{shown}");
                let unread = UNREAD.iter().find(|(name, _)| *name == shown);
                def.unread = unread.map_or(&[], |(_, names)| names);
            }
        }
        for kind in DATES.into_iter().chain(LIKES) {
            let name = format!("{PREFIX}{kind}");
            let Some(Alias::Made(Ty::Struct(st, _))) = self.aliases.get(name.as_str()) else {
                continue;
            };
            let def = Rc::make_mut(&mut self.t.structs[*st]);
            def.own = Some(Rc::new(Own {
                kind,
                args: vec![],
                seal: Seal::Read,
            }));
        }
    }

    pub(crate) fn dated(&self, t: &Ty) -> Option<&'static str> {
        let own = self.t.own(t)?;
        DATES.into_iter().find(|k| *k == own.kind)
    }

    pub(crate) fn date_type(&self, kind: &str) -> Ty {
        let name = format!("{PREFIX}{kind}");
        match self.aliases.get(name.as_str()) {
            Some(Alias::Made(t)) => t.clone(),
            _ => unreachable!("a program that names a date type holds it"),
        }
    }

    pub(crate) fn dated_name(&self, name: &TSTypeName<'_>, span: Span) -> C<Ty> {
        let TSTypeName::QualifiedName(q) = name else {
            return fail(
                span,
                "known-type-form",
                "qualified type names are not supported",
            );
        };
        let kind = q.right.name.as_str();
        let space = matches!(&q.left, TSTypeName::IdentifierReference(id) if id.name == TEMPORAL);
        if space && DATES.contains(&kind) {
            return Ok(self.date_type(kind));
        }
        if space {
            return self.no_date(kind, span);
        }
        fail(
            span,
            "known-type-form",
            "qualified type names are not supported",
        )
    }

    fn no_date<T>(&self, kind: &str, span: Span) -> C<T> {
        let why = left_out(kind).map_or_default(|w| format!(": {w}"));
        fail(
            span,
            "known-name",
            format!(
                "`{TEMPORAL}` has no `{kind}` here{why}; it has PlainDate, PlainTime, PlainDateTime, ZonedDateTime, Instant, Duration and Now"
            ),
        )
    }

    pub(crate) fn is_temporal(&mut self, e: &'s Expression<'s>) -> C<bool> {
        let Expression::Identifier(id) = unparen(e) else {
            return Ok(false);
        };
        Ok(id.name == TEMPORAL && self.free_name(TEMPORAL) && !self.hidden(id)?)
    }

    pub(crate) fn date_class(&mut self, e: &'s Expression<'s>) -> C<Option<&'static str>> {
        let Expression::StaticMemberExpression(m) = unparen(e) else {
            return Ok(None);
        };
        if !self.is_temporal(&m.object)? {
            return Ok(None);
        }
        let name = m.property.name.as_str();
        match DATES.into_iter().chain([NOW]).find(|k| *k == name) {
            Some(kind) => Ok(Some(kind)),
            None => self.no_date(name, m.span),
        }
    }

    pub(crate) fn date_kind_called<T>(&self, c: &'s CallExpression<'s>, name: &str) -> C<T> {
        if name == NOW {
            return fail(
                c.span,
                "callable-values",
                format!("`{TEMPORAL}.{NOW}` is not a function: call `{TEMPORAL}.{NOW}.instant()`"),
            );
        }
        if !DATES.contains(&name) {
            return self.no_date(name, c.span);
        }
        let text = format!("new {}", self.text(c.span));
        fail_fix(
            c.span,
            "callable-values",
            format!("`{TEMPORAL}.{name}` is a class: make one with `{text}`"),
            Some((c.span, text)),
        )
    }

    pub(crate) fn dates_ordered<T>(&self, n: &'s BinaryExpression<'s>, l: &Ty, r: &Ty) -> C<T> {
        let kind = self.name(l);
        if self.dated(l) != self.dated(r) {
            return fail(
                n.span,
                "comparable-values",
                format!("cannot order {kind} and {}", self.name(r)),
            );
        }
        let (a, b) = (self.text(n.left.span()), self.text(n.right.span()));
        let text = format!("{kind}.compare({a}, {b}) {} 0", n.operator.as_str());
        fail_fix(
            n.span,
            "comparable-values",
            format!(
                "`{}` does not order {kind}: write `{text}`",
                n.operator.as_str()
            ),
            Some((n.span, text)),
        )
    }

    pub(crate) fn dates_equal<T>(&self, kind: &str, b: &Pair<'s>, l: &Ty, r: &Ty) -> C<T> {
        let same = !matches!(b.op, B::StrictInequality | B::Inequality);
        let op = if same { "===" } else { "!==" };
        let (x, y) = (self.text(b.left.span()), self.text(b.right.span()));
        let text = match (kind, same) {
            ("Duration", _) => format!("{TEMPORAL}.{kind}.compare({x}, {y}) {op} 0"),
            (_, true) => format!("{x}.equals({y})"),
            (_, false) => format!("!{x}.equals({y})"),
        };
        let there = self.dated(l).is_some() && self.dated(r).is_some();
        let simple = matches!(
            unparen(b.left),
            Expression::Identifier(_)
                | Expression::StaticMemberExpression(_)
                | Expression::CallExpression(_)
        );
        let first = if there {
            ""
        } else {
            "test for `null` first, then "
        };
        fail_fix(
            b.span,
            "comparable-values",
            format!(
                "`{op}` would ask whether two dates are the same object, not the same time: {first}write `{text}`"
            ),
            (there && simple).then_some((b.span, text)),
        )
    }

    pub(crate) fn no_date_name<T>(&self, kind: &str, t: &Ty, name: &str, span: Span) -> C<T> {
        if self.date_part(kind, name).is_some() {
            return fail(
                span,
                "destructure-names",
                format!(
                    "`{name}` of {} is worked out when it is read: write `x.{name}`",
                    self.name(t)
                ),
            );
        }
        self.no_date_part("field", t, name, span)
    }

    pub(crate) fn date_value(&mut self, m: &'s StaticMemberExpression<'s>) -> C<()> {
        let name = m.property.name.as_str();
        if self.is_temporal(&m.object)? {
            if !DATES.contains(&name) && name != NOW {
                return self.no_date(name, m.span);
            }
            return fail(
                m.span,
                "known-name",
                format!(
                    "`{TEMPORAL}.{name}` is not a value: call one of its functions, such as `{TEMPORAL}.{name}.{}(...)`",
                    if name == NOW { "instant" } else { "from" }
                ),
            );
        }
        let Some(kind) = self.date_class(&m.object)? else {
            return Ok(());
        };
        if !["static", "fields"]
            .iter()
            .any(|f| self.library_fn(kind, &format!("{name}${f}")).is_some())
        {
            return self.no_date_static(kind, name, m.span);
        }
        let whole = self.text(m.span);
        let call = match name {
            "compare" => format!("(a, b) => {whole}(a, b)"),
            _ => format!("(x) => {whole}(x)"),
        };
        fail_fix(
            m.span,
            "no-detached-method",
            format!("`{whole}` is called, not taken as a value: `{call}`"),
            (name == "compare").then_some((m.span, call)),
        )
    }

    fn no_date_static<T>(&self, kind: &str, name: &str, span: Span) -> C<T> {
        let has = match kind {
            NOW => {
                "instant, plainDateISO, plainDateTimeISO, plainTimeISO, timeZoneId and zonedDateTimeISO"
            }
            "Instant" => "compare, from, fromEpochMilliseconds and fromEpochNanoseconds",
            _ => "compare and from",
        };
        fail(
            span,
            "known-name",
            format!("`{TEMPORAL}.{kind}` has no `{name}` here: it has {has}"),
        )
    }

    fn first_shape(&mut self, args: &Args<'s>) -> &'static str {
        let Some(first) = args.plain.first().map(|a| unparen(a)) else {
            return "";
        };
        if matches!(first, Expression::ObjectExpression(_)) {
            return "fields";
        }
        match self.tried(|s| s.expr(first, None)).map(|x| x.ty) {
            Some(Ty::Str | Ty::Lits(_)) => "word",
            Some(Ty::Struct(st, _)) if self.t.structs[st].own.is_none() => "fields",
            _ => "",
        }
    }

    pub(crate) fn date_static(
        &mut self,
        (kind, m): (&'static str, &'s StaticMemberExpression<'s>),
        c: &'s CallExpression<'s>,
        args: &Args<'s>,
    ) -> C<Expr> {
        let name = m.property.name.as_str();
        args.counted()?;
        let shape = match name {
            "from" => self.first_shape(args),
            _ => "",
        };
        let formed = self.library_fn(kind, &format!("{name}${shape}"));
        let plain = self.library_fn(kind, &format!("{name}$static"));
        let Some(name) = formed.or(plain) else {
            return self.no_date_static(kind, name, m.span);
        };
        let called = Called {
            name,
            types: None,
            args,
            on: None,
            span: c.span,
        };
        self.library_function(called, None)
    }

    pub(crate) fn date_method(
        &mut self,
        kind: &'static str,
        (on, m): (Expr, &'s StaticMemberExpression<'s>),
        c: &'s CallExpression<'s>,
        args: &Args<'s>,
    ) -> C<Expr> {
        let method = m.property.name.as_str();
        args.counted()?;
        let shape = self.first_shape(args);
        let formed = self.library_fn(kind, &format!("{method}${shape}"));
        let plain = match method {
            "toString" if c.arguments.is_empty() => PLAIN_TEXT,
            method => method,
        };
        let Some(name) = formed.or_else(|| self.library_fn(kind, plain)) else {
            let part = self.date_part(kind, method).is_some();
            if part || self.date_field(&on.ty, method) {
                return fail_fix(
                    c.span,
                    "known-method",
                    format!("`{method}` is a value, not a method: write it without `()`"),
                    Some((c.span, self.text(m.span).to_owned())),
                );
            }
            return self.no_date_part("method", &on.ty, method, m.span);
        };
        self.library_named(name, (on, m), c, args, None)
    }

    fn no_date_part<T>(&self, what: &str, t: &Ty, name: &str, span: Span) -> C<T> {
        let why = left_out(name).map_or_default(|w| format!(": {w}"));
        fail(
            span,
            if what == "method" {
                "known-method"
            } else {
                "known-field"
            },
            format!("{} has no {what} `{name}`{why}", self.name(t)),
        )
    }

    fn date_part(&self, kind: &str, name: &str) -> Option<&'s str> {
        self.library_fn(kind, &format!("{name}$of"))
    }

    pub(crate) fn date_member(
        &mut self,
        kind: &'static str,
        on: Expr,
        name: &str,
        span: Span,
    ) -> C<Expr> {
        if let Some(part) = self.date_part(kind, name) {
            return self.date_call(part, vec![on], span);
        }
        let Ty::Struct(st, _) = on.ty else {
            unreachable!("a date is an object")
        };
        if let Some(i) = self
            .t
            .field_named(st, name)
            .filter(|_| !hidden_part(kind, name))
        {
            let ty = self.t.fields(st)[i].1.clone();
            return Ok(Expr::new(Kind::Field(Box::new(on), i), ty, span));
        }
        if self.library_fn(kind, name).is_some() {
            return fail(
                span,
                "no-detached-method",
                format!(
                    "methods cannot be taken as values: call it, `x.{name}(...)`; there are no detached methods or closures"
                ),
            );
        }
        self.no_date_part("field", &on.ty, name, span)
    }

    pub(crate) fn date_field(&self, t: &Ty, name: &str) -> bool {
        self.dated(t).is_some_and(|kind| {
            let Ty::Struct(st, _) = t else {
                return false;
            };
            self.t.field_named(*st, name).is_some() && !hidden_part(kind, name)
        })
    }

    pub(crate) fn date_call(&mut self, name: &'s str, args: Vec<Expr>, span: Span) -> C<Expr> {
        if self.in_const {
            return super::consts::not_constant(span);
        }
        let target = self.inst_fn(name, vec![], span)?;
        let sig = self.target_sig(target);
        let gives = self.result_of(target)?;
        let Target::Func(func) = target else {
            unreachable!("the library is part of the program")
        };
        let left = sig.params[args.len()..].iter();
        let left = left.map(|p| self.convert(Expr::new(Kind::Null, Ty::NullLit, span), p));
        let given = args.into_iter().zip(&sig.params);
        let given = given.map(|(x, p)| self.convert(x, p));
        let args = given.chain(left).collect();
        Ok(Expr::new(Kind::Call(func, args), gives.ty, span).with(gives.known))
    }

    pub(crate) fn own_text(&mut self, x: Expr) -> C<Expr> {
        let own = self.t.own(&x.ty).expect("a date or a pattern has a text");
        let name = self
            .library_fn(own.kind, PLAIN_TEXT)
            .or_else(|| self.library_fn(own.kind, "toString"))
            .expect("a date or a pattern has a text");
        let span = x.span;
        self.date_call(name, vec![x], span)
    }

    pub(crate) fn like(&self, want: &Ty) -> Option<&'static str> {
        let kind = self.t.own(want.there())?.kind;
        kind.ends_with(LIKE).then_some(kind)
    }

    pub(crate) fn as_like(
        &mut self,
        e: &'s Expression<'s>,
        kind: &'static str,
        want: &Ty,
    ) -> C<Expr> {
        let span = e.span();
        let fields = self.library_fn(kind, "_fields");
        if let (Expression::ObjectExpression(_), Some(name)) = (unparen(e), fields) {
            let target = self.inst_fn(name, vec![], span)?;
            let sig = self.target_sig(target);
            let given = self.expr_as(e, &sig.params[0])?;
            let made = self.date_call(name, vec![given], span)?;
            return Ok(self.convert(made, want));
        }
        let x = self.expr(e, None)?;
        let form = match &x.ty {
            Ty::Str | Ty::Lits(_) => self.library_fn(kind, "_text"),
            Ty::Null(..) => return self.maybe_null(&x.ty, span),
            Ty::Struct(st, _) => match self.t.structs[*st].own.as_ref().map(|own| own.kind) {
                Some(own) => self.library_fn(kind, &format!("_{own}")),
                None => fields,
            },
            _ => None,
        };
        let Some(name) = form else {
            return self.not_like(kind, &x, span);
        };
        let target = self.inst_fn(name, vec![], span)?;
        let sig = self.target_sig(target);
        let x = match x.ty {
            Ty::Lits(_) => self.convert(x, &Ty::Str),
            _ => self.fit(x, &sig.params[0], span)?,
        };
        let made = self.date_call(name, vec![x], span)?;
        Ok(self.convert(made, want))
    }

    fn not_like<T>(&self, kind: &str, x: &Expr, span: Span) -> C<T> {
        let takes = match kind {
            "InstantLike" => {
                "a `Temporal.Instant`, a `Temporal.ZonedDateTime` or text such as `\"2026-03-01T09:00:00Z\"`"
            }
            "ZonedDateTimeLike" => {
                "a `Temporal.ZonedDateTime`, its fields or text such as `\"2026-03-01T09:00[Asia/Seoul]\"`"
            }
            "DurationLike" => {
                "a `Temporal.Duration`, its fields, `{ days: 1 }`, or text such as `\"P1D\"`"
            }
            "PlainTimeLike" => {
                "a `Temporal.PlainTime`, its fields, `{ hour: 9 }`, or text such as `\"09:00\"`"
            }
            "PlainDateTimeLike" => {
                "a `Temporal.PlainDateTime`, its fields or text such as `\"2026-03-01T09:00\"`"
            }
            _ => {
                "a `Temporal.PlainDate`, its fields, `{ year: 2026, month: 3, day: 1 }`, or text such as `\"2026-03-01\"`"
            }
        };
        fail(
            span,
            "type-mismatch",
            format!("this takes {takes}, not {}", self.name(&x.ty)),
        )
    }

    pub(crate) fn new_date(&mut self, kind: &'static str, x: &'s NewExpression<'s>) -> C<Expr> {
        let args = Args::of(&x.arguments);
        args.counted()?;
        let Some(name) = self.library_fn(kind, "_new") else {
            return fail(
                x.span,
                "no-new-resource",
                format!("`{TEMPORAL}.{kind}` is not a class: call `{TEMPORAL}.{kind}.instant()`"),
            );
        };
        let called = Called {
            name,
            types: None,
            args: &args,
            on: None,
            span: x.span,
        };
        self.library_function(called, None)
    }

    pub(crate) fn old_date<T>(&self, how: &str, span: Span) -> C<T> {
        let fix = match how {
            "new Date()" => Some("Temporal.Now.instant()"),
            "Date.now()" => Some("Temporal.Now.instant().epochMilliseconds"),
            _ => None,
        };
        let msg = "`Date` mixes a day, a moment and a time zone in one value: use `Temporal.PlainDate` for a day, `Temporal.Instant` for a moment and `Temporal.ZonedDateTime` for a moment in a place";
        let msg = match fix {
            Some(fix) => format!("{msg}; here `{fix}`"),
            None => format!("{msg}, each read from text with `from`"),
        };
        fail_fix(span, RULE, msg, fix.map(|fix| (span, fix.to_owned())))
    }

    pub(crate) fn is_old_date(&mut self, e: &'s Expression<'s>) -> C<bool> {
        if ident_of(e) != Some("Date") {
            return Ok(false);
        }
        let Expression::Identifier(id) = unparen(e) else {
            return Ok(false);
        };
        Ok(self.free_name("Date") && !self.hidden(id)?)
    }

    pub(crate) fn host_time(&mut self, name: &str, span: Span) -> C<Option<(HostId, Ty)>> {
        let whole = Ty::Num(Num::I64);
        let maybe = whole.clone().or_null();
        let (name, params, ret) = match name {
            "tsw$now" => ("now", vec![], whole),
            "tsw$zone" => ("timeZone", vec![], Ty::Str),
            "tsw$zoneName" => ("zoneName", vec![("zone", Ty::Str)], Ty::Str.or_null()),
            "tsw$offset" => (
                "offset",
                vec![("zone", Ty::Str), ("seconds", whole.clone())],
                whole,
            ),
            "tsw$shift" => (
                "transition",
                vec![("zone", Ty::Str), ("seconds", whole), ("forward", Ty::Bool)],
                maybe,
            ),
            _ => return Ok(None),
        };
        let host = self.given(&format!("{TEMPORAL}.{name}"), params, ret.clone(), span)?;
        Ok(Some((host, ret)))
    }
}
