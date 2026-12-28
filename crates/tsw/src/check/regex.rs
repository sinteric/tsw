use std::collections::HashMap;
use std::rc::Rc;

use oxc_ast::ast::{Argument, CallExpression, Expression, RegExpLiteral, StaticMemberExpression};
use oxc_span::{GetSpan, Span};

use crate::ir::{Capture, Expr, Func, Kind, Local, Safe, Shape, Src, Stmt, StmtKind, Target};
use crate::known::{Known, Value};
use crate::library::PREFIX;
use crate::regex::{Refusal, Regex};
use crate::syntax::unparen;
use crate::types::{FnSig, Own, Seal, Spot, Ty};

use super::calls::{Counted, is_fn};
use super::library::Called;
use super::resolve::Alias;
use super::rest::Args;
use super::{C, Check, Fail, fail, fail_fix};

pub(crate) const PATTERN: &str = "RegExp";
pub(crate) const MATCH: &str = "Match";
pub(crate) const PARSE: &str = "parseRegExp";
const MATCH_NAMES: [&str; 2] = ["RegExpExecArray", "RegExpMatchArray"];
const TAKERS: [&str; 6] = [
    "match",
    "matchAll",
    "replace",
    "replaceAll",
    "search",
    "split",
];
const ONLY_PATTERNS: [&str; 3] = ["match", "matchAll", "search"];
pub(super) const MEMORY_RULE: &str = "regex-no-memory";
const GLOBAL_RULE: &str = "regex-needs-g";

#[derive(Default)]
pub(crate) struct Patterns<'s> {
    pub(super) all: Vec<Regex>,
    pub(super) at: HashMap<&'s str, usize>,
    pub(super) recalls: HashMap<usize, &'s str>,
}

fn refused(r: Refusal) -> Fail {
    let Refusal {
        span,
        rule,
        msg,
        fix,
    } = r;
    match fail_fix::<()>(span, rule, msg, fix) {
        Err(f) => f,
        Ok(()) => unreachable!("a refusal is an error"),
    }
}

impl<'s> Check<'s> {
    pub(crate) fn note_patterns(&mut self) {
        let name = format!("{PREFIX}{PATTERN}");
        let Some(Alias::Made(Ty::Struct(st, _))) = self.aliases.get(name.as_str()) else {
            return;
        };
        let def = Rc::make_mut(&mut self.t.structs[*st]);
        PATTERN.clone_into(&mut def.name);
        def.own = Some(Rc::new(Own {
            kind: PATTERN,
            args: vec![],
            seal: Seal::Read,
        }));
    }

    pub(crate) fn patterned(&self, t: &Ty) -> Option<&'static str> {
        let own = self.t.own(t)?;
        [PATTERN, MATCH].into_iter().find(|k| *k == own.kind)
    }

    fn pattern_type(&self) -> Option<Ty> {
        let name = format!("{PREFIX}{PATTERN}");
        match self.aliases.get(name.as_str()) {
            Some(Alias::Made(t)) => Some(t.clone()),
            _ => None,
        }
    }

    pub(crate) fn pattern_named(&mut self, n: &str, span: Span) -> C<Option<Ty>> {
        if !self.free_name(n) {
            return Ok(None);
        }
        if n == PATTERN {
            return Ok(self.pattern_type());
        }
        if !MATCH_NAMES.contains(&n) {
            return Ok(None);
        }
        let texts = Ty::Array(Box::new(Ty::Str.or_null()), Seal::Read, None);
        self.match_of(texts, span).map(Some)
    }

    fn match_of(&mut self, texts: Ty, span: Span) -> C<Ty> {
        let name = self.library_alias(MATCH);
        self.inst_type(name, vec![texts], span)
    }

    pub(crate) fn library_alias(&self, kind: &str) -> &'s str {
        let name = format!("{PREFIX}{kind}");
        let found = self.gtypes.get_key_value(name.as_str());
        found.expect("a program with a pattern holds its types").0
    }

    pub(crate) fn regex(&mut self, lit: &'s RegExpLiteral<'s>) -> C<Expr> {
        let text = self.text(lit.span);
        let id = match self.patterns.at.get(text) {
            Some(id) => *id,
            None => {
                self.patterns
                    .all
                    .push(Regex::read(lit).map_err(|r| refused(*r))?);
                self.patterns.at.insert(text, self.patterns.all.len() - 1);
                self.patterns.all.len() - 1
            }
        };
        let ty = self
            .pattern_type()
            .expect("a program with a pattern holds its types");
        let Regex { source, flags, .. } = &self.patterns.all[id];
        let shown = format!("/{source}/{flags}");
        let known = Known::one(Value::Regex(id, shown.into()));
        Ok(Expr::new(Kind::Regex(id), ty, lit.span).with(Some(known)))
    }

    pub(super) fn known_patterns(&self, x: &Expr) -> Option<Vec<&Regex>> {
        let known = x.known.as_ref().filter(|k| !k.is_empty())?;
        let one = |v: &Value| match v {
            Value::Regex(id, _) => Some(&self.patterns.all[*id]),
            _ => None,
        };
        known.vals.iter().map(one).collect()
    }

    pub(crate) fn pattern_id(&self, pattern: Expr) -> Expr {
        let Ty::Struct(st, _) = pattern.ty else {
            unreachable!("a pattern is a struct")
        };
        let i = self.t.field_named(st, "id").expect("a pattern has an id");
        let span = pattern.span;
        Expr::new(Kind::Field(Box::new(pattern), i), Ty::I64, span)
    }

    pub(crate) fn called_by_name(
        &mut self,
        c: &'s CallExpression<'s>,
        name: &str,
        args: Counted<'_, 's>,
        exp: Option<&Ty>,
    ) -> C<Expr> {
        let name = format!("{PREFIX}{name}");
        let name = self.gfns.get_key_value(name.as_str());
        let called = Called {
            name: name
                .expect("a program holds the parts of the library that it names")
                .0,
            types: c.type_arguments.as_deref(),
            args: &Args::given(args.to_vec()),
            on: None,
            span: c.span,
        };
        self.library_function(called, exp)
    }

    fn global(&self, x: &Expr) -> Option<bool> {
        let all = self.known_patterns(x)?;
        let first = all.first()?.global;
        all.iter().all(|r| r.global == first).then_some(first)
    }

    pub(crate) fn match_texts(&self, x: Expr) -> Expr {
        let x = self.apparent(x);
        let Ty::Struct(st, _) = x.ty else { return x };
        if self.patterned(&x.ty) != Some(MATCH) {
            return x;
        }
        let i = self
            .t
            .field_named(st, "all")
            .expect("a match has its texts");
        let (ty, span) = (self.t.field(st, i).1.clone(), x.span);
        Expr::new(Kind::Field(Box::new(x), i), ty, span)
    }

    pub(crate) fn texts_or_none(&mut self, x: Expr) -> Expr {
        let Ty::Null(made, _) = x.ty.clone() else {
            return x;
        };
        if self.patterned(&made) != Some(MATCH) {
            return x;
        }
        let span = x.span;
        let at = self.new_local((*made).clone());
        let texts = self.match_texts(Expr::new(Kind::Local(at), *made, span));
        let ty = Ty::Array(Box::new(Ty::Str.or_null()), Seal::Read, None).or_null();
        let rest = self.convert(texts, &ty);
        Expr::new(Kind::Safe(Box::new(Safe { on: x, at, rest })), ty, span)
    }

    pub(crate) fn surely_at(&self, list: Expr, i: f64, span: Span) -> C<Result<Expr, Expr>> {
        let of_match =
            matches!(&list.kind, Kind::Field(m, _) if self.patterned(&m.ty) == Some(MATCH));
        if let Some(spots) = list.ty.spots().cloned() {
            if of_match && i >= spots.len() as f64 {
                return fail(
                    span,
                    "match-has-group",
                    format!(
                        "this pattern has {} group(s), so the match has nothing at {i}: put `(...)` around the part to take out",
                        spots.len() - 1
                    ),
                );
            }
            return self.spot_at(list, &spots, i, span).map(Ok);
        }
        if !of_match || i != 0.0 {
            return Ok(Err(list));
        }
        let first = Expr::new(Kind::Int(0), Ty::I64, span);
        let kind = Kind::Index(Box::new(list), Box::new(first));
        let maybe = Expr::new(kind, Ty::Str.or_null(), span);
        Ok(Ok(Expr::new(Kind::NotNull(Box::new(maybe)), Ty::Str, span)))
    }

    pub(crate) fn pattern_member(
        &mut self,
        kind: &'static str,
        on: Expr,
        name: &str,
        span: Span,
    ) -> C<Expr> {
        if kind == MATCH && name == "length" {
            let all = self.match_texts(on);
            return self.member(all, name, span);
        }
        if let Some(part) = self.library_fn(kind, &format!("{name}$of")) {
            return self.date_call(part, vec![on], span);
        }
        let shown = match kind {
            PATTERN => ["source", "flags", ""],
            _ => ["index", "input", "groups"],
        };
        let Ty::Struct(st, _) = on.ty else {
            unreachable!("a pattern and a match are objects")
        };
        if shown.contains(&name)
            && let Some(i) = self.t.field_named(st, name)
        {
            let ty = self.t.field(st, i).1.clone();
            return Ok(Expr::new(Kind::Field(Box::new(on), i), ty, span));
        }
        self.no_pattern_part(kind, name, span)
    }

    pub(crate) fn no_pattern_part<T>(&self, kind: &str, name: &str, span: Span) -> C<T> {
        if name == "lastIndex" {
            return fail(
                span,
                MEMORY_RULE,
                "a pattern remembers no place here: go through the matches with `for (const m of text.matchAll(pattern))`",
            );
        }
        if kind == PATTERN && matches!(name, "test" | "exec" | "toString") {
            return fail(
                span,
                "no-detached-method",
                format!(
                    "methods cannot be taken as values: call it, `x.{name}(...)`; there are no detached methods or closures"
                ),
            );
        }
        let has = match kind {
            PATTERN => {
                "source, flags, global, ignoreCase, multiline, dotAll, unicode, sticky, test, exec and toString"
            }
            _ => "index, input, groups, length and the methods of a readonly list",
        };
        let shown = if kind == PATTERN {
            PATTERN
        } else {
            MATCH_NAMES[0]
        };
        fail(
            span,
            "known-field",
            format!("{shown} has no `{name}`: it has {has}"),
        )
    }

    fn texts_known(&self, p: &Expr) -> Option<Ty> {
        let all = self.known_patterns(p)?;
        let first = all.first()?;
        if all.iter().any(|r| r.names.len() != first.names.len()) {
            return None;
        }
        let spot = |i: usize| {
            let sure = i == 0 || all.iter().all(|r| r.sure[i - 1]);
            Spot {
                ty: if sure { Ty::Str } else { Ty::Str.or_null() },
                known: None,
            }
        };
        let spots = (0..=first.names.len()).map(spot).collect();
        Some(Ty::fixed_list(&Ty::Str.or_null(), None, spots))
    }

    fn has_names(&self, p: &Expr) -> bool {
        self.known_patterns(p)
            .is_none_or(|all| all.iter().any(|r| r.names.iter().any(Option::is_some)))
    }

    fn matched_as(&mut self, mut x: Expr, p: Option<Ty>) -> C<Expr> {
        let Some(texts) = p else { return Ok(x) };
        let made = self.match_of(texts, x.span)?;
        x.ty = match &x.ty {
            Ty::Null(_, n) => made.or(Some(*n)),
            _ => {
                let items = self.library_alias("Items");
                self.inst_type(items, vec![made], x.span)?
            }
        };
        Ok(x)
    }

    pub(crate) fn pattern_method(
        &mut self,
        (on, m): (Expr, &'s StaticMemberExpression<'s>),
        c: &'s CallExpression<'s>,
        args: &Args<'s>,
    ) -> C<Expr> {
        let method = m.property.name.as_str();
        match method {
            "toString" => {
                return self.library_named(self.pattern_part("toString"), (on, m), c, args, None);
            }
            "test" | "exec" => {}
            _ => return self.no_pattern_part(PATTERN, method, m.span),
        }
        let known = self.known_patterns(&on);
        if let Some(all) = &known
            && all.iter().any(|r| r.global)
        {
            return self.remembers(m, c, args, all.iter().any(|r| r.sticky));
        }
        let form = match known {
            None => "given",
            Some(_) if self.has_names(&on) => "named",
            Some(_) => "plain",
        };
        if method == "test" {
            let form = if form == "given" { form } else { "plain" };
            let name = self.pattern_part(&format!("test${form}"));
            let made = self.library_named(name, (on, m), c, args, None)?;
            self.note_recall(&made, form, method);
            return Ok(made);
        }
        let texts = self.texts_known(&on);
        let name = self.pattern_part(&format!("exec${form}"));
        let made = self.library_named(name, (on, m), c, args, None)?;
        self.note_recall(&made, form, method);
        self.matched_as(made, texts)
    }

    fn note_recall(&mut self, made: &Expr, form: &str, method: &'s str) {
        if form == "given"
            && let Kind::Call(to, _) = made.kind
        {
            self.patterns.recalls.insert(to, method);
        }
    }

    fn remembers<T>(
        &self,
        m: &'s StaticMemberExpression<'s>,
        c: &'s CallExpression<'s>,
        args: &Args<'s>,
        sticky: bool,
    ) -> C<T> {
        let method = m.property.name.as_str();
        let at = unparen(&m.object).span();
        let text = args.plain.first().map_or("text", |a| self.text(a.span()));
        let every = format!(
            "go through every match with `for (const m of {text}.matchAll({}))`",
            self.text(at)
        );
        let in_loop = self.sharing.match_loops.get(&c.span.start);
        let (way, fix) = match in_loop {
            Some(each) => {
                let fix = each.map(|e| {
                    let [to, text, pattern] = [e.to, e.text, e.pattern].map(|s| self.text(s));
                    let new = format!("for (const {to} of {text}.matchAll({pattern})) ");
                    (e.head, new)
                });
                (every, fix)
            }
            None => {
                let fix = without_g(self.text(at)).map(|t| (at, t));
                let first = if sticky {
                    "to look only at the start of a text, begin the pattern with `^` and leave `gy` out"
                } else {
                    "leave `g` out"
                };
                let way = match method {
                    "test" => first.to_owned(),
                    _ => format!("{first}, or {every}"),
                };
                (way, fix)
            }
        };
        fail_fix(
            m.span,
            MEMORY_RULE,
            format!(
                "with the flag `g`, JavaScript's `{method}` goes on from where the last call stopped, so the same call gives another answer the next time: {way}"
            ),
            fix,
        )
    }

    fn pattern_part(&self, name: &str) -> &'s str {
        self.library_fn(PATTERN, name)
            .expect("a program with a pattern holds what works on it")
    }

    fn is_pattern(&mut self, e: &'s Expression<'s>) -> bool {
        if matches!(unparen(e), Expression::RegExpLiteral(_)) {
            return true;
        }
        let Some(want) = self.pattern_type() else {
            return false;
        };
        let x = self.tried(|s| s.expr(e, None));
        x.is_some_and(|x| self.t.assignable(x.ty.there(), &want) && x.ty != Ty::Never)
    }

    pub(crate) fn pattern_call(
        &mut self,
        on: Expr,
        m: &'s StaticMemberExpression<'s>,
        c: &'s CallExpression<'s>,
        args: &Args<'s>,
    ) -> C<Result<Expr, Expr>> {
        let method = m.property.name.as_str();
        let Some(first) = args.plain.first().filter(|_| TAKERS.contains(&method)) else {
            return Ok(Err(on));
        };
        if !self.is_pattern(first) {
            if ONLY_PATTERNS.contains(&method) {
                return self.not_a_pattern(method, first);
            }
            return Ok(Err(on));
        }
        args.counted()?;
        let p = self.expr(first, None)?;
        if let Ty::Null(..) = p.ty {
            return self.maybe_null(&p.ty, first.span());
        }
        self.global_ok(method, first, &p)?;
        let named = self.has_names(&p);
        let form = match method {
            "match" => match self.global(&p) {
                Some(true) => "match$all",
                Some(false) if named => "match$named",
                Some(false) => "match$one",
                None => return self.match_unknown(m, first),
            },
            "matchAll" if named => "matchAll$named",
            "matchAll" => "matchAll$plain",
            "replace" | "replaceAll" if args.plain.len() == 2 => {
                return self.replaced((on, m), c, args, p).map(Ok);
            }
            "replace" | "replaceAll" => {
                return fail(
                    c.span,
                    "argument-count",
                    format!("{method} takes 2 argument(s): what to find, and the new text"),
                );
            }
            "split" => {
                self.split_ok(first, &p)?;
                method
            }
            _ => method,
        };
        let texts = self.texts_known(&p);
        let made = self.library_named(self.pattern_part(form), (on, m), c, args, None)?;
        Ok(Ok(match form {
            "match$one" | "match$named" | "matchAll$named" | "matchAll$plain" => {
                self.matched_as(made, texts)?
            }
            _ => made,
        }))
    }

    fn not_a_pattern<T>(&mut self, method: &str, e: &'s Expression<'s>) -> C<T> {
        let x = self.expr(e, None)?;
        let fix = match unparen(e) {
            Expression::StringLiteral(s) if !s.value.is_empty() => {
                let g = if method == "matchAll" { "g" } else { "" };
                let source = s.value.as_str().map(between_slashes);
                source.map(|t| (s.span, format!("/{t}/{g}")))
            }
            _ => None,
        };
        fail_fix(
            e.span(),
            "type-mismatch",
            format!(
                "`{method}` takes a regular expression, `/abc/`, not {}: to look for a text, use `includes`, `indexOf` or `split`",
                self.name(&x.ty)
            ),
            fix,
        )
    }

    fn match_unknown<T>(&self, m: &'s StaticMemberExpression<'s>, e: &'s Expression<'s>) -> C<T> {
        let (text, p) = (self.text(m.object.span()), self.text(e.span()));
        fail(
            m.span,
            "match-knows-its-pattern",
            format!(
                "`match` gives every text it finds with the flag `g` and one match without it, and this pattern comes from elsewhere: take the first with `{p}.exec({text})`, or go through all with `{text}.matchAll({p})`"
            ),
        )
    }

    fn global_ok(&self, method: &str, e: &'s Expression<'s>, p: &Expr) -> C<()> {
        let some_without = self
            .known_patterns(p)
            .is_some_and(|all| all.iter().any(|r| !r.global));
        if !method.ends_with("All") || !some_without {
            return Ok(());
        }
        let end = Span::empty(unparen(e).span().end);
        let fix = matches!(unparen(e), Expression::RegExpLiteral(_)).then(|| (end, "g".to_owned()));
        fail_fix(
            e.span(),
            GLOBAL_RULE,
            format!(
                "`{method}` goes through every match, and that takes a pattern with the flag `g`"
            ),
            fix,
        )
    }

    fn split_ok(&self, e: &'s Expression<'s>, p: &Expr) -> C<()> {
        let Some(known) = self.known_patterns(p) else {
            return Ok(());
        };
        if known.iter().any(|r| r.sticky) {
            let written = matches!(unparen(e), Expression::RegExpLiteral(_));
            let text = self.text(unparen(e).span());
            let flags = text.rfind('/').filter(|_| written);
            return fail_fix(
                e.span(),
                "regex-left-out",
                "`split` cuts at every match in the text and passes over the flag `y`: leave `y` out",
                flags.map(|at| {
                    let new = text[..at].to_owned() + &text[at..].replace('y', "");
                    (unparen(e).span(), new)
                }),
            );
        }
        if known.iter().all(|r| r.names.is_empty()) {
            return Ok(());
        }
        fail(
            p.span,
            "split-without-groups",
            "JavaScript's `split` puts what each group found between the parts: group with `(?:...)`, which finds the same and keeps nothing",
        )
    }

    fn replaced(
        &mut self,
        (on, m): (Expr, &'s StaticMemberExpression<'s>),
        c: &'s CallExpression<'s>,
        args: &Args<'s>,
        p: Expr,
    ) -> C<Expr> {
        let method = m.property.name.as_str();
        let to = args.plain[1];
        let arrow = match unparen(to) {
            Expression::ArrowFunctionExpression(f) => Some(f),
            _ => None,
        };
        let makes = arrow.is_some()
            || self
                .tried(|s| s.expr(to, None))
                .is_some_and(|x| is_fn(&x.ty));
        if !makes {
            self.new_text_ok(to, &p)?;
            let name = self.pattern_part(&format!("{method}$text"));
            let made = self.library_named(name, (on, m), c, args, None);
            return made;
        }
        let count = arrow.map(|f| f.params.items.len());
        let texts = self.texts_known(&p);
        if count.is_some_and(|n| n <= 1) || texts.is_none() {
            if count.is_some_and(|n| n > 1) {
                return fail(
                    to.span(),
                    "match-knows-its-pattern",
                    "this pattern comes from elsewhere, so what its groups are is not known here: take the whole text it found, `(found) => ...`, or go through `text.matchAll(pattern)`",
                );
            }
            let name = self.pattern_part(&format!("{method}$whole"));
            let made = self.library_named(name, (on, m), c, args, None);
            return made;
        }
        let texts = texts.expect("a known pattern");
        let spots = Rc::clone(texts.spots().expect("a known pattern has its groups"));
        let mut params: Vec<Ty> = spots.iter().map(|s| s.ty.clone()).collect();
        params.extend([Ty::I64, Ty::Str]);
        let named = self.has_names(&p) && count.is_none_or(|n| n > params.len());
        let name = self.pattern_part(if named {
            "replace$named"
        } else {
            "replace$match"
        });
        let target = self.inst_fn(name, vec![], c.span)?;
        let sig = self.target_sig(target);
        let Target::Func(func) = target else {
            unreachable!("the library is part of the program")
        };
        let made = self.match_of(texts, c.span)?;
        if named {
            let Ty::Struct(st, _) = made else {
                unreachable!("a match is an object")
            };
            let i = self
                .t
                .field_named(st, "groups")
                .expect("a match has groups");
            params.push(self.t.field(st, i).1.there().clone());
        }
        let own = FnSig {
            params,
            rest: false,
            ret: Ty::Str,
            asy: false,
        };
        let own = Ty::Fn(self.t.fn_index(own));
        let f = self.expr_as(to, &own)?;
        let Ty::Fn(k) = sig.params[2] else {
            unreachable!("a replacement is made by a function")
        };
        let f = self.given_apart(f, k, &made)?;
        let args = [on, p].into_iter().zip(&sig.params);
        let mut args: Vec<Expr> = args.map(|(x, p)| self.convert(x, p)).collect();
        args.push(f);
        Ok(Expr::new(Kind::Call(func, args), Ty::Str, c.span))
    }

    fn given_apart(&mut self, f: Expr, k: usize, made: &Ty) -> C<Expr> {
        let Ty::Fn(own) = f.ty else {
            unreachable!("only a function is passed on")
        };
        let (own, want) = (Rc::clone(&self.t.fns[own]), Rc::clone(&self.t.fns[k]));
        let span = f.span;
        let func = self.reserve(Rc::clone(&want));
        let plain = |ty: &Ty| Local {
            ty: ty.clone(),
            cell: false,
        };
        let (f, waited) = self.waited_first(f);
        let locals = vec![plain(&want.params[0]), plain(&f.ty)];
        let found = || Expr::new(Kind::Local(0), made.clone(), span);
        let texts = self.match_texts(found());
        let spots = Rc::clone(texts.ty.spots().expect("a known pattern has its groups"));
        let mut args = vec![];
        for (i, want) in own.params.iter().enumerate() {
            let x = match i.checked_sub(spots.len()) {
                None => {
                    let texts = self.match_texts(found());
                    self.spot_at(texts, &spots, i as f64, span)?
                }
                Some(0) => self.pattern_member(MATCH, found(), "index", span)?,
                Some(1) => self.pattern_member(MATCH, found(), "input", span)?,
                Some(_) => {
                    let x = self.pattern_member(MATCH, found(), "groups", span)?;
                    let ty = x.ty.there().clone();
                    Expr::new(Kind::NotNull(Box::new(x)), ty, span)
                }
            };
            args.push(self.convert(x, want));
        }
        let callee = Expr::new(Kind::Local(1), f.ty.clone(), span);
        let kind = Kind::CallValue(Box::new(callee), args);
        let body = Expr::new(kind, Ty::Str, span);
        let caps = vec![Capture {
            src: Src::Value(f),
            inner: 1,
        }];
        self.done[func] = Some(Func {
            name: "function value".to_owned(),
            span,
            shape: Shape::Value {
                ty: k,
                caps,
                changes: false,
            },
            params: vec![0],
            locals,
            lams: vec![],
            ret: Ty::Str,
            asy: false,
            body: vec![Stmt {
                kind: StmtKind::Return(Some(body)),
                span,
            }],
        });
        Ok(self.after(waited, Expr::new(Kind::Closure(func), Ty::Fn(k), span)))
    }

    fn new_text_ok(&mut self, to: &'s Expression<'s>, p: &Expr) -> C<()> {
        let texts: Vec<(String, Span)> = match unparen(to) {
            Expression::TemplateLiteral(t) => {
                let part = |q: &oxc_ast::ast::TemplateElement<'_>| {
                    let text = q.value.cooked.as_ref().and_then(|t| t.as_str());
                    (text.unwrap_or("").to_owned(), q.span)
                };
                t.quasis.iter().map(part).collect()
            }
            _ => {
                let x = self.expr(to, None)?;
                let one = |v: &Value| match v {
                    Value::Str(s) => Some((s.to_string(), to.span())),
                    _ => None,
                };
                x.known
                    .iter()
                    .flat_map(|k| k.vals.iter())
                    .filter_map(one)
                    .collect()
            }
        };
        let groups = self.known_patterns(p);
        let (count, names) = groups.map_or((usize::MAX, true), |all| {
            let most = all.iter().map(|r| r.names.len()).max();
            (most.unwrap_or(0), self.has_names(p))
        });
        for (text, span) in &texts {
            let Some(command) = command_in(text, count, names) else {
                continue;
            };
            let fix = matches!(unparen(to), Expression::StringLiteral(_))
                .then(|| self.as_function(text, p))
                .flatten();
            let way = match &fix {
                Some(f) => format!("`{f}`"),
                None => "`(found, one, two) => ...`".to_owned(),
            };
            return fail_fix(
                *span,
                "replacement-as-written",
                format!(
                    "the new text goes in as it is written, and JavaScript would read `{command}` in it as a command: pass a function that gives the text, {way}"
                ),
                fix.map(|f| (to.span(), f)),
            );
        }
        Ok(())
    }

    fn as_function(&self, text: &str, p: &Expr) -> Option<String> {
        let texts = self.texts_known(p)?;
        let spots = texts.spots()?;
        let all = self.known_patterns(p)?;
        let names = &all.first()?.names;
        let mut out = String::new();
        let (mut most, mut rest) = (0, text);
        while let Some(at) = rest.find('$') {
            out.push_str(&in_template(&rest[..at]));
            rest = &rest[at..];
            let command = command_in(rest, names.len(), self.has_names(p));
            let Some(command) = command.filter(|c| rest.starts_with(c)) else {
                out.push('$');
                rest = &rest[1..];
                continue;
            };
            rest = &rest[command.len()..];
            let group = match command {
                "$$" => {
                    out.push('$');
                    continue;
                }
                "$&" => 0,
                "$`" | "$'" => return None,
                c => match c.strip_prefix("$<") {
                    Some(name) => {
                        let name = name.strip_suffix('>');
                        1 + names.iter().position(|n| n.as_deref() == name)?
                    }
                    None => c[1..].parse().ok()?,
                },
            };
            most = most.max(group);
            let (name, sure) = (group_name(group), !matches!(spots[group].ty, Ty::Null(..)));
            let or = if sure { "" } else { " ?? \"\"" };
            out.extend(["${", &name, or, "}"]);
        }
        out.push_str(&in_template(rest));
        let params: Vec<String> = (0..=most).map(group_name).collect();
        Some(format!("({}) => `{out}`", params.join(", ")))
    }

    pub(crate) fn made_pattern<T>(&self, given: &[Argument<'_>], span: Span) -> C<T> {
        let written = |a: &Argument<'_>| match a {
            Argument::StringLiteral(s) => s.value.as_str().map(str::to_owned),
            _ => None,
        };
        let given_nothing = given.is_empty();
        let given: Option<Vec<String>> = given.iter().map(written).collect();
        let literal = given.and_then(|given| {
            let (source, flags) = match &given[..] {
                [source] => (source, ""),
                [source, flags] => (source, flags.as_str()),
                _ => return None,
            };
            (!source.is_empty()).then(|| format!("/{}/{flags}", between_slashes(source)))
        });
        if let Some(literal) = literal {
            return fail_fix(
                span,
                "regex-in-program",
                "a pattern is written between slashes, `/abc/`, so that it is checked and turned into code when tsw compiles",
                Some((span, literal)),
            );
        }
        let text = self.text(span);
        let given = text
            .find('(')
            .map(|at| (span, format!("{PARSE}{}", &text[at..])));
        fail_fix(
            span,
            "regex-in-program",
            "a pattern that comes as text is read by `parseRegExp(text, flags)`, which gives `{ ok: true; pattern }` or `{ ok: false; error }` with the reason: to look for the text itself, use `includes`, `indexOf`, `split` or `replaceAll`",
            given.filter(|_| !given_nothing),
        )
    }

    pub(crate) fn no_match_literal<T>(&self, kind: &str, span: Span) -> C<T> {
        let msg = match kind {
            PATTERN => "a pattern is written between slashes, `/abc/`",
            _ => "a match comes from `exec`, `match` or `matchAll`",
        };
        fail(span, "new-for-classes", msg)
    }
}

pub(super) fn without_g(literal: &str) -> Option<String> {
    let flags = literal.rfind('/').filter(|_| literal.starts_with('/'))? + 1;
    if literal[flags..].contains('y') {
        return None;
    }
    Some(literal[..flags].to_owned() + &literal[flags..].replace('g', ""))
}

fn between_slashes(source: &str) -> String {
    let mut out = String::new();
    let (mut after, mut in_class) = (false, false);
    for c in source.chars() {
        match c {
            '/' if !after && !in_class => out.push_str("\\/"),
            '\n' => out.push_str(if after { "n" } else { "\\n" }),
            '\r' => out.push_str(if after { "r" } else { "\\r" }),
            c => out.push(c),
        }
        match c {
            _ if after => {}
            '[' => in_class = true,
            ']' => in_class = false,
            _ => {}
        }
        after = c == '\\' && !after;
    }
    out
}

fn group_name(i: usize) -> String {
    match i {
        0 => "found".to_owned(),
        i => format!("g{i}"),
    }
}

fn in_template(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('`', "\\`")
        .replace("${", "\\${")
        .replace('\n', "\\n")
}

fn command_in(text: &str, groups: usize, names: bool) -> Option<&str> {
    let mut from = 0;
    while let Some(at) = text[from..].find('$') {
        let rest = &text[from + at..];
        let bytes = rest.as_bytes();
        let digit = |i: usize| bytes.get(i).copied().filter(u8::is_ascii_digit);
        let number = |b: u8| usize::from(b - b'0');
        let len = match bytes.get(1) {
            Some(b'$' | b'&' | b'`' | b'\'') => Some(2),
            Some(b'<') if names => rest.find('>').map(|i| i + 1),
            _ => match (digit(1), digit(2)) {
                (Some(a), Some(b)) if (1..=groups).contains(&(number(a) * 10 + number(b))) => {
                    Some(3)
                }
                (Some(a), _) if (1..=groups).contains(&number(a)) => Some(2),
                _ => None,
            },
        };
        if let Some(len) = len {
            return Some(&rest[..len]);
        }
        from += at + 1;
    }
    None
}
