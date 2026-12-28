use std::fmt::Write as _;
use std::rc::Rc;

use oxc_ast::ast::{BinaryOperator, CallExpression, Expression, StaticMemberExpression};
use oxc_span::{GetSpan, Span};

use crate::ir::{
    Expr, Func, FuncId, Kind, LocalId, Loop, Part, Piece, Place, Shape, Stmt, StmtKind, Target,
};
use crate::known::{Known, Value};
use crate::library::{DATES, PREFIX};
use crate::syntax::{ident_of, unparen};
use crate::types::{FnSig, Nil, Num, Own, Ro, Shape as TyShape, Ty};

use super::calls::Counted;
use super::decl::{Job, Work};
use super::forms::Late;
use super::library::Called;
use super::regex::PATTERN;
use super::rest::Args;
use super::undo::Made;
use super::{C, Check, Frame, fail, fail_fix};

pub(crate) const PARSE: &str = "parseJson";
pub(crate) const JSON: &str = "JSON";
const TYPES_RULE: &str = "json-types";
const TYPED_RULE: &str = "json-needs-type";
const STRINGIFY: &str = "tsw$JSON$stringify$static";
const SHOWN_NAMES: usize = 12;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Way {
    Read,
    Name,
    Write,
    Text,
}

impl Way {
    fn name(self) -> &'static str {
        match self {
            Way::Read => "tsw$readJson",
            Way::Name => "tsw$jsonName",
            Way::Write => "tsw$writeJson",
            Way::Text => "tsw$textOf",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Form {
    Text,
    Number,
    Flag,
    List,
    Object,
}

impl Form {
    fn shown(self) -> &'static str {
        match self {
            Form::Text => "a text",
            Form::Number => "a number",
            Form::Flag => "true or false",
            Form::List => "a list",
            Form::Object => "an object",
        }
    }
}

#[derive(Clone)]
pub(crate) struct Coder {
    way: Way,
    ty: Ty,
    pub(crate) span: Span,
}

pub(super) struct Body {
    span: Span,
    pub(super) out: Vec<Stmt>,
}

impl Body {
    pub(super) fn new(span: Span) -> Body {
        Body { span, out: vec![] }
    }

    pub(super) fn add(&mut self, kind: StmtKind) {
        let span = self.span;
        self.out.push(Stmt { kind, span });
    }

    pub(super) fn when(&mut self, test: Expr, then: Body) {
        self.add(StmtKind::If(test, then.out, vec![]));
    }

    pub(super) fn when_throw(&mut self, test: Expr, error: Expr) {
        let mut then = Body::new(self.span);
        then.add(StmtKind::Throw(error));
        self.when(test, then);
    }

    pub(super) fn when_return(&mut self, test: Expr, value: Expr) {
        let mut then = Body::new(self.span);
        then.add(StmtKind::Return(Some(value)));
        self.when(test, then);
    }

    pub(super) fn local(&self, id: LocalId, ty: &Ty) -> Expr {
        Expr::new(Kind::Local(id), ty.clone(), self.span)
    }

    pub(super) fn text(&self, s: impl Into<String>) -> Expr {
        Expr::new(Kind::Str(s.into()), Ty::Str, self.span)
    }

    fn texts(&self, all: impl IntoIterator<Item = String>) -> Expr {
        let all = all.into_iter().map(|s| Piece::One(self.text(s)));
        Expr::new(Kind::Array(all.collect()), Ty::arr(Ty::Str), self.span)
    }

    pub(super) fn whole(&self, v: usize) -> Expr {
        Expr::new(Kind::Int(v as i128), Ty::I64, self.span)
    }

    pub(super) fn flag(&self, v: bool) -> Expr {
        Expr::new(Kind::Bool(v), Ty::Bool, self.span)
    }

    pub(super) fn is_form(&self, held: LocalId, form: Form) -> Expr {
        same(self.local(held, &Ty::I64), self.whole(form as usize))
    }

    pub(super) fn is(&self, x: LocalId, kind: &Ty) -> Expr {
        let x = Box::new(self.local(x, &Ty::Unknown));
        Expr::new(Kind::Is(x, kind.clone()), Ty::Bool, self.span)
    }

    pub(super) fn found(&self, x: LocalId, kind: &Ty) -> Expr {
        let x = Box::new(self.local(x, &Ty::Unknown));
        Expr::new(Kind::Narrow(x, false), kind.clone(), self.span)
    }
}

pub(crate) fn json_text(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if c < ' ' => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn one_of(names: &[String]) -> String {
    let shown = names.iter().take(SHOWN_NAMES);
    let shown: Vec<String> = shown.map(|n| json_text(n)).collect();
    let more = names.len() - shown.len();
    match (&shown[..], more) {
        (_, 1..) => format!("one of {} or {more} more", shown.join(", ")),
        ([one], _) => one.clone(),
        ([first @ .., last], _) => format!("{} or {last}", first.join(", ")),
        ([], _) => String::new(),
    }
}

fn instead(own: &Own) -> Option<&'static str> {
    match own.family() {
        kind if own.keyed() || DATES.contains(&kind) => None,
        PATTERN => Some("its text, `x.source`"),
        "Map" => Some("a `Record`, `Object.fromEntries(m)`, or a list, `[...m]`"),
        "Set" => Some("a list, `[...s]`"),
        _ => Some("a list of what it gives, `[...x]`"),
    }
}

fn same(a: Expr, b: Expr) -> Expr {
    let span = a.span;
    let kind = Kind::Compare(BinaryOperator::StrictEquality, Box::new(a), Box::new(b));
    Expr::new(kind, Ty::Bool, span)
}

pub(super) fn number_made(n: Num, v: &Value, span: Span) -> Expr {
    let kind = if n.is_float() {
        Kind::Float(v.number())
    } else {
        Kind::Int(v.number() as i128)
    };
    Expr::new(kind, Ty::Num(n), span)
}

impl<'s> Check<'s> {
    fn json_form(&self, t: &Ty) -> Form {
        match t {
            Ty::Num(_) | Ty::Nums(..) | Ty::Dec => Form::Number,
            Ty::Bool | Ty::Is(_) => Form::Flag,
            Ty::Array(..) => Form::List,
            t if self.t.tuple(t).is_some() => Form::List,
            Ty::Struct(..) | Ty::Union(..) | Ty::Cases(..) if self.dated(t).is_none() => {
                Form::Object
            }
            _ => Form::Text,
        }
    }

    pub(crate) fn parse_json(
        &mut self,
        c: &'s CallExpression<'s>,
        args: Counted<'_, 's>,
        exp: Option<&Ty>,
    ) -> C<Expr> {
        let types = c.type_arguments.as_deref();
        let Some([written]) = types.map(|t| &t.params[..]) else {
            return fail(
                c.span,
                TYPED_RULE,
                format!(
                    "`{PARSE}` checks the text against a type: write the type that it holds, `{PARSE}<Settings>({})`",
                    args.first().map_or("text", |a| self.text(a.span())),
                ),
            );
        };
        let ty = self.resolve(written)?;
        self.json_type(&ty, written.span())?;
        let name = format!("{PREFIX}{PARSE}");
        let (name, _) = self
            .gfns
            .get_key_value(name.as_str())
            .expect("a program that reads JSON holds the reader");
        let called = Called {
            name,
            types,
            args: &Args::given(args.to_vec()),
            on: None,
            span: c.span,
        };
        self.library_function(called, exp)
    }

    pub(crate) fn json_static(
        &mut self,
        c: &'s CallExpression<'s>,
        m: &'s StaticMemberExpression<'s>,
        args: &Args<'s>,
    ) -> C<Expr> {
        match m.property.name.as_str() {
            "stringify" => self.stringify(c, args.counted()?),
            "parse" => self.untyped_parse(c, None),
            name => self.no_static(JSON, name, m.span),
        }
    }

    pub(crate) fn untyped_parse<T>(
        &self,
        c: &CallExpression<'s>,
        typed: Option<(Span, Span)>,
    ) -> C<T> {
        let text = c.arguments.first().map_or("text", |a| self.text(a.span()));
        let named = typed.map_or("Settings", |(t, _)| self.text(t));
        let call = format!("{PARSE}<{named}>({text})");
        let fix = typed.map(|(_, whole)| (whole, call.clone()));
        fail_fix(
            c.span,
            TYPED_RULE,
            format!(
                "`JSON.parse` gives a value that nothing has checked: `{call}` checks the text against its type, and gives `{{ ok: true; value }}` or `{{ ok: false; error }}` with the reason"
            ),
            fix,
        )
    }

    fn stringify(&mut self, c: &'s CallExpression<'s>, args: Counted<'_, 's>) -> C<Expr> {
        let (value, rest) = match args {
            [value, rest @ ..] if rest.len() <= 2 => (*value, rest),
            _ => {
                return fail(
                    c.span,
                    "argument-count",
                    "`JSON.stringify` takes a value, and `null` and the indent after it when the text is for people to read: `JSON.stringify(value, null, 2)`",
                );
            }
        };
        if let Some(by) = rest.first()
            && !matches!(unparen(by), Expression::NullLiteral(_))
        {
            return fail(
                by.span(),
                "argument-count",
                "`JSON.stringify` takes no function and no list of names here: make an object with the fields to write, and pass that",
            );
        }
        let gap = match rest.get(1) {
            Some(e) => self.gap(e)?,
            None => Expr::new(Kind::Str(String::new()), Ty::Str, c.span),
        };
        let x = self.expr(value, None)?;
        let x = self.own_type(x)?;
        let ty = x.ty.clone().value().plain();
        if matches!(ty, Ty::NullLit) || ty.may_be_missing() {
            return fail(
                value.span(),
                TYPES_RULE,
                format!(
                    "{} has no JSON text when it is missing: test it first, or write `x ?? null`",
                    self.name(&x.ty)
                ),
            );
        }
        if self.holds_unknown(&ty) {
            let x = self.convert(x, &Ty::Unknown);
            return self.library_made(STRINGIFY, vec![Ty::Unknown], vec![x, gap], c.span);
        }
        self.json_type(&ty, value.span())?;
        let x = Expr {
            ty: ty.clone(),
            ..x
        };
        self.library_made(STRINGIFY, vec![ty], vec![x, gap], c.span)
    }

    fn gap(&mut self, e: &'s Expression<'s>) -> C<Expr> {
        let x = self.expr(e, None)?;
        if matches!(x.ty, Ty::Str | Ty::Lits(_)) {
            return Ok(self.convert(x, &Ty::Str));
        }
        let x = self.fit(x, &Ty::I64, e.span())?;
        self.library_made("tsw$indentOf", vec![], vec![x], e.span())
    }

    pub(super) fn library_made(
        &mut self,
        name: &str,
        types: Vec<Ty>,
        args: Vec<Expr>,
        span: Span,
    ) -> C<Expr> {
        let (name, _) = self
            .gfns
            .get_key_value(name)
            .unwrap_or_else(|| unreachable!("the library has `{name}`"));
        let target = self.inst_fn(name, types, span)?;
        let sig = self.target_sig(target);
        let Target::Func(func) = target else {
            unreachable!("the library is part of the program")
        };
        let args = args.into_iter().zip(&sig.params);
        let args = args.map(|(x, p)| self.stored_as(x, p)).collect();
        let gives = self.result_of(target)?;
        Ok(Expr::new(Kind::Call(func, args), gives.ty, span))
    }

    fn stored_as(&self, x: Expr, to: &Ty) -> Expr {
        if self.t.record(&x.ty).is_some() || self.t.record(to).is_some() {
            return Expr {
                ty: to.clone(),
                ..x
            };
        }
        self.convert(x, to)
    }

    fn json_type(&self, ty: &Ty, span: Span) -> C<()> {
        self.json_in(ty, "", span, &mut vec![])
    }

    fn json_in(&self, ty: &Ty, at: &str, span: Span, seen: &mut Vec<Ty>) -> C<()> {
        let plain = self.t.bound(ty).plain();
        let no = |why: &str| {
            let whole = self.name(ty);
            let place = match at {
                "" => format!("{whole} has no form in JSON"),
                at => format!("`{at}` is {whole}, which has no form in JSON"),
            };
            fail(span, TYPES_RULE, format!("{place}: {why}"))
        };
        match &plain {
            Ty::Num(_)
            | Ty::Nums(..)
            | Ty::Bool
            | Ty::Str
            | Ty::Dec
            | Ty::Lits(_)
            | Ty::Forms(_)
            | Ty::Is(_) => Ok(()),
            Ty::Param(_) | Ty::Unknown => Ok(()),
            Ty::Array(el, ..) => self.json_in(el, &format!("{at}[0]"), span, seen),
            Ty::Null(t, _) => self.json_in(t, at, span, seen),
            Ty::Mix(parts) => {
                for (k, t) in parts.iter().enumerate() {
                    self.json_in(t, at, span, seen)?;
                    let form = self.json_form(t);
                    if parts[..k].iter().any(|p| self.json_form(p) == form) {
                        return no(&format!("JSON writes two of its kinds as {}", form.shown()));
                    }
                }
                Ok(())
            }
            Ty::Union(u, _) | Ty::Cases(u, ..) if self.t.told_by_class(*u) => {
                no("give each member a field that tells them apart")
            }
            Ty::Union(u, _) | Ty::Cases(u, ..) => {
                let all = self.t.unions[*u].variants.clone();
                all.iter()
                    .try_for_each(|v| self.json_in(&Ty::Struct(*v, Ro::Mut), at, span, seen))
            }
            Ty::Struct(st, _) => {
                if seen.contains(&plain) {
                    return Ok(());
                }
                seen.push(plain.clone());
                let def = Rc::clone(&self.t.structs[*st]);
                if self.t.error_class(&plain).is_some() {
                    return no("write its `message`");
                }
                if def.cls.is_some() {
                    return no(
                        "a class has methods and private parts: use an object type with the fields to keep",
                    );
                }
                if let Some(own) = &def.own {
                    return match instead(own) {
                        Some(why) => no(&format!("use {why}")),
                        None if own.keyed() => {
                            self.json_in(&own.args[1], &format!("{at}[...]"), span, seen)
                        }
                        None => Ok(()),
                    };
                }
                let tuple = def.shape == TyShape::Tuple;
                def.fields.iter().try_for_each(|(n, t)| {
                    let at = match (tuple, at) {
                        (true, _) => format!("{at}[{n}]"),
                        (_, "") => n.clone(),
                        _ => format!("{at}.{n}"),
                    };
                    self.json_in(t, &at, span, seen)
                })
            }
            Ty::Fn(_) | Ty::Method(_) => no("leave it out of the type"),
            Ty::Res(_) => no("use what it holds"),
            Ty::Places => no("use an `i64`"),
            _ => no("give the type that it is"),
        }
    }

    pub(crate) fn json_call(
        &mut self,
        c: &'s CallExpression<'s>,
        way: Way,
        args: Counted<'_, 's>,
    ) -> C<Expr> {
        let written = c.type_arguments.as_deref();
        let mut out = vec![];
        for a in args {
            out.push(self.expr(a, None)?);
        }
        let ty = match written {
            Some(t) => self.resolve(&t.params[0])?,
            None => out[1].ty.clone(),
        };
        let to = out.remove(0);
        match way {
            Way::Read => self.json_read(&ty, to),
            Way::Name | Way::Text => Ok(self.coded(way, &ty, vec![to])),
            Way::Write => {
                let x = out.pop().expect("a writer takes a value");
                self.json_write(&ty, to, x)
            }
        }
    }

    pub(super) fn json_read(&mut self, ty: &Ty, r: Expr) -> C<Expr> {
        let (plain, span) = (ty.plain(), r.span);
        let text = |s: String| Expr::new(Kind::Str(s), Ty::Str, span);
        let made = match &plain {
            Ty::Num(n) => {
                let name = format!("tsw$read{}", n.name().to_uppercase());
                self.library_made(&name, vec![], vec![r], span)?
            }
            Ty::Nums(n, vals) => {
                let all = vals.iter().map(|v| Piece::One(number_made(*n, v, span)));
                let list = Expr::new(Kind::Array(all.collect()), Ty::arr(Ty::Num(*n)), span);
                let what = text(Known::listed(Rc::clone(vals)).shown(" or "));
                let types = vec![Ty::Num(*n)];
                let made = self.library_made("tsw$readAmong", types, vec![r, list, what], span)?;
                return Ok(self.convert(Expr::new(made.kind, plain.clone(), span), ty));
            }
            Ty::Bool => self.library_made("tsw$readBoolean", vec![], vec![r], span)?,
            Ty::Str => self.library_made("tsw$readString", vec![], vec![r], span)?,
            Ty::Forms(all) => {
                let what = text(format!("a text like {}", all.ts()));
                let types = vec![plain.clone()];
                let made = self.library_made("tsw$readFormed", types, vec![r, what], span)?;
                return Ok(self.convert(Expr::new(made.kind, plain.clone(), span), ty));
            }
            Ty::Dec => self.library_made("tsw$readDecimal", vec![], vec![r], span)?,
            Ty::Null(t, _) => {
                let types = vec![(**t).clone()];
                self.library_made("tsw$readNullable", types, vec![r], span)?
            }
            Ty::Array(el, ..) => {
                let types = vec![(**el).clone()];
                self.library_made("tsw$readList", types, vec![r], span)?
            }
            Ty::Lits(set) => {
                let what = one_of(&self.t.lits[*set].members);
                let types = vec![plain.clone()];
                self.library_made("tsw$readName", types, vec![r, text(what)], span)?
            }
            t if self.dated(t).is_some() => {
                let kind = self.dated(t).expect("the test above");
                self.library_made(&format!("{PREFIX}{kind}$readJson"), vec![], vec![r], span)?
            }
            t => match self.t.record(t) {
                Some(own) => self.read_record(&own, r)?,
                None => self.coded(Way::Read, &plain, vec![r]),
            },
        };
        let made = self.stored_as(made, &plain);
        Ok(self.convert(made, ty))
    }

    fn read_record(&mut self, own: &Own, r: Expr) -> C<Expr> {
        let span = r.span;
        let name = format!("{PREFIX}{}$readJson", own.kind);
        let [key, value] = [0, 1].map(|i| own.args[i].plain());
        match own.kind {
            "Keyed" => {
                let all = self.key_consts(&key, span).into_iter().map(Piece::One);
                let all = Expr::new(Kind::Array(all.collect()), Ty::arr(key.clone()), span);
                self.library_made(&name, vec![key, value], vec![r, all], span)
            }
            "Partial" => self.library_made(&name, vec![key, value], vec![r], span),
            _ if matches!(key, Ty::Forms(_)) => {
                self.library_made("tsw$Partial$readJson", vec![key, value], vec![r], span)
            }
            _ => self.library_made(&name, vec![value], vec![r], span),
        }
    }

    fn key_consts(&self, key: &Ty, span: Span) -> Vec<Expr> {
        match key {
            Ty::Lits(set) => (0..self.t.lits[*set].members.len())
                .map(|k| Expr::new(Kind::Lit(k), key.clone(), span))
                .collect(),
            Ty::Nums(n, vals) => vals.iter().map(|v| number_made(*n, v, span)).collect(),
            _ => unreachable!("the keys are a union"),
        }
    }

    pub(super) fn json_write(&mut self, ty: &Ty, w: Expr, x: Expr) -> C<Expr> {
        let (plain, span) = (ty.plain().opened().0, w.span);
        let x = self.stored_as(x, &plain);
        match &plain {
            Ty::Num(Num::F64) => self.library_made("tsw$writeNumber", vec![], vec![w, x], span),
            Ty::Num(Num::F32) => self.library_made("tsw$writeSingle", vec![], vec![w, x], span),
            Ty::Is(_) => {
                let x = self.convert(x, &Ty::Bool);
                self.library_made("tsw$writePlain", vec![Ty::Bool], vec![w, x], span)
            }
            Ty::Num(_) | Ty::Bool | Ty::Dec => {
                self.library_made("tsw$writePlain", vec![plain], vec![w, x], span)
            }
            Ty::Str | Ty::Lits(_) => self.library_made("tsw$writeString", vec![], vec![w, x], span),
            Ty::Null(t, _) => {
                let types = vec![(**t).clone()];
                let x = self.convert(x, &(**t).clone().or_null());
                self.library_made("tsw$writeNullable", types, vec![w, x], span)
            }
            Ty::Array(el, ..) => {
                let types = vec![(**el).clone()];
                self.library_made("tsw$writeList", types, vec![w, x], span)
            }
            t if self.dated(t).is_some() => {
                let kind = self.dated(t).expect("the test above");
                let name = format!("{PREFIX}{kind}$writeJson");
                self.library_made(&name, vec![], vec![w, x], span)
            }
            t => match self.t.record(t) {
                Some(own) => {
                    let kind = if own.kind == "Keyed" {
                        "Keyed"
                    } else {
                        "Record"
                    };
                    let types = own.args.iter().map(Ty::plain).collect();
                    let name = format!("{PREFIX}{kind}$writeJson");
                    self.library_made(&name, types, vec![w, x], span)
                }
                None => Ok(self.coded(Way::Write, &plain, vec![w, x])),
            },
        }
    }

    pub(super) fn coded(&mut self, way: Way, ty: &Ty, args: Vec<Expr>) -> Expr {
        let span = args[0].span;
        let gives = match way {
            Way::Read => ty.clone(),
            Way::Name => ty.clone().or_null(),
            Way::Write => Ty::Void,
            Way::Text => Ty::Str,
        };
        let key = (way.name(), vec![ty.clone()]);
        let func = match self.fn_insts.get(&key) {
            Some(Target::Func(f)) => *f,
            _ => self.new_coder(way, ty, &args, &gives),
        };
        Expr::new(Kind::Call(func, args), gives, span)
    }

    fn new_coder(&mut self, way: Way, ty: &Ty, args: &[Expr], ret: &Ty) -> FuncId {
        let func = self.reserve(Rc::new(FnSig {
            params: args.iter().map(|a| a.ty.clone()).collect(),
            rest: false,
            ret: ret.clone(),
            asy: false,
        }));
        let coder = Coder {
            way,
            ty: ty.clone(),
            span: args[0].span,
        };
        if *ty == Ty::Unknown && way != Way::Read {
            self.late.push(Late::new(func, coder));
        } else {
            self.jobs.push(Job {
                func,
                gcx: self.gcx.clone(),
                work: Work::Json(coder),
                ran: false,
            });
        }
        let key = (way.name(), vec![ty.clone()]);
        self.made.push(Made::Fn(key.clone()));
        self.fn_insts.insert(key, Target::Func(func));
        func
    }

    pub(crate) fn json_code(&mut self, coder: &Coder, sig: &FnSig) -> C<Func> {
        self.frames.push(Frame::new());
        let params: Vec<LocalId> = sig
            .params
            .iter()
            .map(|t| self.new_local(t.clone()))
            .collect();
        let body = self.json_body(coder, sig, &params);
        let fr = self.frames.pop().expect("the frame pushed above");
        Ok(Func {
            name: format!("{} of {}", coder.way.name(), self.name(&coder.ty)),
            span: coder.span,
            shape: Shape::Plain,
            locals: fr.locals,
            lams: fr.lams,
            params,
            ret: sig.ret.clone(),
            asy: false,
            body: body?,
        })
    }

    fn json_body(&mut self, coder: &Coder, sig: &FnSig, params: &[LocalId]) -> C<Vec<Stmt>> {
        let to = Expr::new(Kind::Local(params[0]), sig.params[0].clone(), coder.span);
        let own = |t: &Ty| match t {
            Ty::Struct(st, _) | Ty::Union(st, _) => *st,
            _ => unreachable!("other types have a coder in the library"),
        };
        let tuple = self.t.tuple(&coder.ty).is_some();
        match (coder.way, &coder.ty) {
            (Way::Text, _) => self.unknown_shown(params[0], &to),
            (Way::Read, Ty::Unknown) => self.unknown_reader(&to),
            (Way::Write, Ty::Unknown) => self.unknown_writer(&to, params[1]),
            (Way::Name, t) => self.name_reader(t, &to),
            (Way::Read, Ty::Mix(parts)) => self.kind_reader(&coder.ty, parts, &to),
            (Way::Write, Ty::Mix(parts)) => self.kind_writer(&coder.ty, parts, &to, params[1]),
            (Way::Read, Ty::Is(b)) => self.flag_reader(*b, &to),
            (Way::Read, Ty::Union(u, _)) if !self.t.unions[*u].told.is_empty() => {
                self.told_reader(*u, &to)
            }
            (Way::Read, Ty::Union(u, _)) => self.union_reader(*u, &to),
            (Way::Read, t) if tuple => self.tuple_reader(own(t), &to),
            (Way::Read, t) => self.object_reader(own(t), &to),
            (Way::Write, Ty::Union(u, _)) if !self.t.unions[*u].told.is_empty() => {
                let all = self.t.unions[*u].variants.iter();
                let all: Vec<Ty> = all.map(|st| Ty::Struct(*st, Ro::Mut)).collect();
                self.kind_writer(&coder.ty, &all, &to, params[1])
            }
            (Way::Write, Ty::Union(u, _)) => Ok(self.union_writer(*u, &to, params[1])),
            (Way::Write, t) => self.object_writer(own(t), tuple, &to, params[1]),
        }
    }

    pub(super) fn json_part(&mut self, name: &str, args: Vec<Expr>) -> C<Expr> {
        let span = args[0].span;
        self.library_made(name, vec![], args, span)
    }

    fn name_reader(&mut self, ty: &Ty, r: &Expr) -> C<Vec<Stmt>> {
        let mut b = Body::new(r.span);
        if matches!(ty, Ty::Forms(_)) {
            let types = vec![ty.clone()];
            let name = self.library_made("tsw$readFormedName", types, vec![again(r)], r.span)?;
            b.add(StmtKind::Return(Some(name)));
            return Ok(b.out);
        }
        let names = self.t.key_names(ty).expect("a name is one of a union");
        for (m, one) in names.into_iter().zip(self.key_consts(ty, r.span)) {
            let test = self.json_part("tsw$readIs", vec![again(r), b.text(m)])?;
            b.when_return(test, self.convert(one, &ty.clone().or_null()));
        }
        let none = Expr::new(Kind::Null, ty.clone().or_null(), r.span);
        b.add(StmtKind::Return(Some(none)));
        Ok(b.out)
    }

    fn flag_reader(&mut self, value: bool, r: &Expr) -> C<Vec<Stmt>> {
        let mut b = Body::new(r.span);
        let args = vec![again(r), b.flag(value)];
        b.add(StmtKind::Expr(self.json_part("tsw$readExactly", args)?));
        let made = Expr::new(Kind::Bool(value), Ty::Is(value), r.span);
        b.add(StmtKind::Return(Some(made)));
        Ok(b.out)
    }

    fn kind_reader(&mut self, whole: &Ty, parts: &[Ty], r: &Expr) -> C<Vec<Stmt>> {
        let mut b = Body::new(r.span);
        let form = self.new_local(Ty::I64);
        let read = self.json_part("tsw$readForm", vec![again(r)])?;
        b.add(StmtKind::Let(form, read));
        let mut shown = vec![];
        for part in parts {
            let own = self.json_form(part);
            shown.push(match part {
                Ty::Lits(set) => one_of(&self.t.lits[*set].members),
                Ty::Forms(all) => format!("a text like {}", all.ts()),
                _ => own.shown().to_owned(),
            });
            let test = b.is_form(form, own);
            let one = self.json_read(part, again(r))?;
            b.when_return(test, self.convert(one, whole));
        }
        let args = vec![
            again(r),
            self.json_field(r, "at"),
            b.text(shown.join(" or ")),
        ];
        b.add(StmtKind::Throw(self.json_part("tsw$unlike", args)?));
        Ok(b.out)
    }

    fn kind_writer(&mut self, whole: &Ty, parts: &[Ty], w: &Expr, x: LocalId) -> C<Vec<Stmt>> {
        let mut b = Body::new(w.span);
        for part in parts {
            let test = Kind::Is(Box::new(b.local(x, whole)), part.clone());
            let test = Expr::new(test, Ty::Bool, w.span);
            let one = Kind::Narrow(Box::new(b.local(x, whole)), false);
            let one = Expr::new(one, part.clone(), w.span);
            let mut then = Body::new(w.span);
            then.add(StmtKind::Expr(self.json_write(part, again(w), one)?));
            b.when(test, then);
        }
        Ok(b.out)
    }

    fn json_field(&self, r: &Expr, name: &str) -> Expr {
        let Ty::Struct(st, _) = r.ty else {
            unreachable!("a coder is an object of the library")
        };
        let at = self.t.field_named(st, name).expect("the library has it");
        let ty = self.t.field(st, at).1.clone();
        Expr::new(Kind::Field(Box::new(again(r)), at), ty, r.span)
    }

    fn union_reader(&mut self, u: usize, r: &Expr) -> C<Vec<Stmt>> {
        let mut b = Body::new(r.span);
        let def = Rc::clone(&self.t.unions[u]);
        let kinds: Vec<Value> = (0..def.variants.len())
            .map(|v| self.t.kind_of(u, v).expect("each member has its kind"))
            .collect();
        let quoted = matches!(kinds[0], Value::Str(_));
        let names: Vec<String> = kinds.iter().map(kind_text).collect();
        let what = if quoted {
            one_of(&names)
        } else {
            names.join(" or ")
        };
        let args = vec![again(r), b.text(&def.tag), b.flag(quoted), b.text(&what)];
        b.add(StmtKind::Expr(self.json_part("tsw$readTag", args)?));
        for (v, name) in def.variants.iter().zip(names) {
            let test = self.json_part("tsw$readIs", vec![again(r), b.text(name)])?;
            let one = self.coded(Way::Read, &Ty::Struct(*v, Ro::Mut), vec![again(r)]);
            b.when_return(test, self.convert(one, &Ty::Union(u, Ro::Mut)));
        }
        let args = vec![again(r), self.json_field(r, "from"), b.text(what)];
        b.add(StmtKind::Throw(self.json_part("tsw$unlike", args)?));
        Ok(b.out)
    }

    fn told_reader(&mut self, u: usize, r: &Expr) -> C<Vec<Stmt>> {
        let mut b = Body::new(r.span);
        let def = Rc::clone(&self.t.unions[u]);
        let own: Vec<Vec<&str>> = def
            .variants
            .iter()
            .map(|st| self.t.told_fields(*st, &def.told))
            .collect();
        let shown = own.iter().filter(|own| !own.is_empty()).map(|own| {
            let all: Vec<String> = own.iter().map(|n| json_text(n)).collect();
            all.join(" and ")
        });
        let shown = shown.collect::<Vec<_>>().join(", or ");
        let marks = own.iter().map(|own| {
            let mark = |n: &String| if own.contains(&n.as_str()) { '1' } else { '0' };
            def.told.iter().map(mark).collect()
        });
        let args = vec![
            again(r),
            b.texts(def.told.iter().cloned()),
            b.texts(marks),
            b.text(shown),
        ];
        let at = self.new_local(Ty::I64);
        let read = self.json_part("tsw$readMember", args)?;
        b.add(StmtKind::Let(at, read));
        let whole = Ty::Union(u, Ro::Mut);
        let (last, first) = def.variants.split_last().expect("a union has members");
        for (k, st) in first.iter().enumerate() {
            let test = same(b.local(at, &Ty::I64), b.whole(k));
            let one = self.coded(Way::Read, &Ty::Struct(*st, Ro::Mut), vec![again(r)]);
            b.when_return(test, self.convert(one, &whole));
        }
        let one = self.coded(Way::Read, &Ty::Struct(*last, Ro::Mut), vec![again(r)]);
        b.add(StmtKind::Return(Some(self.convert(one, &whole))));
        Ok(b.out)
    }

    fn object_reader(&mut self, st: usize, r: &Expr) -> C<Vec<Stmt>> {
        let mut b = Body::new(r.span);
        let start = self.new_local(Ty::I64);
        let args = vec![again(r), b.whole(usize::from(b'{')), b.text("an object")];
        b.add(StmtKind::Let(start, self.json_part("tsw$readOpen", args)?));
        let fields = self.t.fields(st).to_vec();
        let mut held = vec![];
        for (i, (_, ty)) in fields.iter().enumerate() {
            let value = self.new_local(ty.clone());
            let seen = self.new_local(Ty::Bool);
            b.add(StmtKind::Let(seen, b.flag(false)));
            if self.t.left_out(st, i) {
                let none = Expr::new(Kind::Null, ty.clone(), r.span);
                b.add(StmtKind::Let(value, none));
            }
            held.push((value, seen));
        }
        let mut each = Body::new(r.span);
        for (i, ((name, ty), (value, seen))) in fields.iter().zip(&held).enumerate() {
            let test = self.json_part("tsw$readIs", vec![again(r), b.text(name)])?;
            let mut then = Body::new(r.span);
            let twice = self.json_part("tsw$twice", vec![again(r), b.text(name)])?;
            then.when_throw(b.local(*seen, &Ty::Bool), twice);
            let own = match ty {
                Ty::Null(t, Nil::Missing) if self.t.left_out(st, i) => &**t,
                t => t,
            };
            let read = self.json_read(own, again(r))?;
            let read = self.convert(read, ty);
            then.add(StmtKind::Set(Place::Local(*value), read));
            then.add(StmtKind::Set(Place::Local(*seen), b.flag(true)));
            then.add(StmtKind::Continue);
            each.when(test, then);
        }
        each.add(StmtKind::Expr(
            self.json_part("tsw$readAny", vec![again(r)])?,
        ));
        b.add(StmtKind::Loop(Box::new(Loop {
            test: Some(self.json_part("tsw$readKey", vec![again(r)])?),
            after: false,
            step: vec![],
            body: each.out,
        })));
        let mut parts = vec![];
        for (i, ((name, ty), (value, seen))) in fields.iter().zip(&held).enumerate() {
            if !self.t.left_out(st, i) {
                let args = vec![again(r), b.local(start, &Ty::I64), b.text(name)];
                let gone = Kind::Not(Box::new(b.local(*seen, &Ty::Bool)));
                let gone = Expr::new(gone, Ty::Bool, r.span);
                b.when_throw(gone, self.json_part("tsw$lacking", args)?);
            }
            parts.push(Part::Field(i, b.local(*value, ty)));
        }
        let made = Expr::new(Kind::Object(parts), Ty::Struct(st, Ro::Mut), r.span);
        b.add(StmtKind::Return(Some(made)));
        Ok(b.out)
    }

    fn tuple_reader(&mut self, st: usize, r: &Expr) -> C<Vec<Stmt>> {
        let mut b = Body::new(r.span);
        let start = self.new_local(Ty::I64);
        let args = vec![again(r), b.whole(usize::from(b'[')), b.text("a list")];
        b.add(StmtKind::Let(start, self.json_part("tsw$readOpen", args)?));
        let fields = self.t.fields(st).to_vec();
        let size = match fields.len() {
            1 => "1 value".to_owned(),
            n => format!("{n} values"),
        };
        let whole = |b: &Body| vec![again(r), b.local(start, &Ty::I64), b.text(&size)];
        let mut parts = vec![];
        for (i, (_, ty)) in fields.iter().enumerate() {
            b.add(StmtKind::Expr(self.json_part("tsw$readSpot", whole(&b))?));
            let value = self.new_local(ty.clone());
            b.add(StmtKind::Let(value, self.json_read(ty, again(r))?));
            parts.push(Part::Field(i, b.local(value, ty)));
        }
        b.add(StmtKind::Expr(self.json_part("tsw$readLast", whole(&b))?));
        let made = Expr::new(Kind::Object(parts), Ty::Struct(st, Ro::Mut), r.span);
        b.add(StmtKind::Return(Some(made)));
        Ok(b.out)
    }

    fn union_writer(&mut self, u: usize, w: &Expr, x: LocalId) -> Vec<Stmt> {
        let mut b = Body::new(w.span);
        let whole = Ty::Union(u, Ro::Mut);
        let def = Rc::clone(&self.t.unions[u]);
        let tag = self.t.field_named(def.variants[0], &def.tag);
        let tag = tag.expect("each member has the tag");
        for v in &def.variants {
            let at = self.t.field_named(*v, &def.tag);
            let ty = self.t.fields(*v)[at.expect("each member has the tag")]
                .1
                .clone();
            let kind = match ty {
                Ty::Is(value) => Kind::Bool(value),
                _ => Kind::Lit(0),
            };
            let own = Expr::new(kind, ty.clone(), w.span);
            let held = Kind::Field(Box::new(b.local(x, &whole)), tag);
            let held = Expr::new(held, ty, w.span);
            let test = same(held, own);
            let one = Ty::Struct(*v, Ro::Mut);
            let value = Kind::Narrow(Box::new(b.local(x, &whole)), false);
            let value = Expr::new(value, one.clone(), w.span);
            let mut then = Body::new(w.span);
            let write = self.coded(Way::Write, &one, vec![again(w), value]);
            then.add(StmtKind::Expr(write));
            b.when(test, then);
        }
        b.out
    }

    fn object_writer(&mut self, st: usize, tuple: bool, w: &Expr, x: LocalId) -> C<Vec<Stmt>> {
        let mut b = Body::new(w.span);
        let whole = Ty::Struct(st, Ro::Mut);
        let (open, close) = if tuple { ("[", "]") } else { ("{", "}") };
        let args = vec![again(w), b.text(open)];
        b.add(StmtKind::Expr(self.json_part("tsw$writeOpen", args)?));
        for (i, (name, ty)) in self.t.fields(st).to_vec().into_iter().enumerate() {
            let field = || {
                let on = Expr::new(Kind::Local(x), whole.clone(), w.span);
                Expr::new(Kind::Field(Box::new(on), i), ty.clone(), w.span)
            };
            let mut one = Body::new(w.span);
            one.add(StmtKind::Expr(if tuple {
                self.json_part("tsw$writeNext", vec![again(w)])?
            } else {
                self.json_part("tsw$writeKey", vec![again(w), b.text(json_text(&name))])?
            }));
            let there = match &ty {
                Ty::Null(t, Nil::Missing) if self.t.left_out(st, i) => Some((**t).clone()),
                _ => None,
            };
            let Some(there) = there else {
                one.add(StmtKind::Expr(self.json_write(&ty, again(w), field())?));
                b.out.extend(one.out);
                continue;
            };
            let value = Kind::Narrow(Box::new(field()), false);
            let value = Expr::new(value, there.clone(), w.span);
            one.add(StmtKind::Expr(self.json_write(&there, again(w), value)?));
            let test = Kind::IsNull(Box::new(field()), false);
            b.when(Expr::new(test, Ty::Bool, w.span), one);
        }
        let args = vec![again(w), b.text(close)];
        b.add(StmtKind::Expr(self.json_part("tsw$writeClose", args)?));
        Ok(b.out)
    }
}

pub(crate) fn json_parsed<'b, 's>(e: &'b Expression<'s>) -> Option<&'b CallExpression<'s>> {
    let Expression::CallExpression(c) = unparen(e) else {
        return None;
    };
    let Expression::StaticMemberExpression(m) = &c.callee else {
        return None;
    };
    (ident_of(&m.object) == Some(JSON) && m.property.name == "parse").then_some(&**c)
}

fn kind_text(v: &Value) -> String {
    match v {
        Value::Str(s) => s.to_string(),
        v => v.shown(),
    }
}

pub(super) fn again(x: &Expr) -> Expr {
    let Kind::Local(id) = x.kind else {
        unreachable!("a coder is held in a local")
    };
    Expr::new(Kind::Local(id), x.ty.clone(), x.span)
}
