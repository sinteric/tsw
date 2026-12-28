use std::rc::Rc;

use oxc_ast::ast::{
    BindingPattern, CallExpression, Expression, IdentifierReference, NewExpression,
    StaticMemberExpression, TSTypeParameterInstantiation,
};
use oxc_span::{GetSpan, Span};

use crate::ir::{ByteOp, Expr, Kind, Lib, Piece, Target};
use crate::known::{Known, Value};
use crate::library::{CHARACTERS, NEW_LIST, PREFIX, call_name};
use crate::regex::CHARACTER_TABLE;
use crate::syntax::unparen;
use crate::types::{Nil, Num, Ty};

use super::calls::Counted;
use super::collections::walks;
use super::cond::Test;
use super::consts::not_constant;
use super::equal::made_here;
use super::expr::spreads_arrays;
use super::flow::Fact;
use super::infer::Code;
use super::json::Way;
use super::lends::Callee;
use super::params::param_named;
use super::rest::Args;
use super::targs::Around;
use super::together::given;
use super::widen::Origin;
use super::{C, Check, fail, fail_fix};

const PLACES: &str = "new-array";
const SEARCH: &str = "search-compares-values";

pub(crate) struct Called<'a, 's> {
    pub(crate) name: &'s str,
    pub(crate) types: Option<&'s TSTypeParameterInstantiation<'s>>,
    pub(crate) args: &'a Args<'s>,
    pub(crate) on: Option<(Expr, &'s Expression<'s>)>,
    pub(crate) span: Span,
}

const ANY_FOUND: &str = "tsw$foundAny";

impl<'s> Check<'s> {
    pub(crate) fn in_library(&self, span: Span) -> bool {
        span.start >= self.library_from
    }

    pub(crate) fn library_fn(&self, kind: &str, method: &str) -> Option<&'s str> {
        let name = format!("{PREFIX}{kind}${method}");
        self.gfns.get_key_value(name.as_str()).map(|(n, _)| *n)
    }

    pub(crate) fn library_method(
        &mut self,
        kind: &str,
        (on, m): (Expr, &'s StaticMemberExpression<'s>),
        c: &'s CallExpression<'s>,
        args: &Args<'s>,
        exp: Option<&Ty>,
    ) -> C<Expr> {
        let method = m.property.name.as_str();
        if matches!((kind, method), ("Map" | "Set", "has" | "get" | "delete"))
            && let Some(key) = args.plain.first()
        {
            self.not_new(key, c.span)?;
        }
        match self.library_fn(kind, method) {
            Some(name) => {
                let x = self.library_named(name, (on, m), c, args, exp)?;
                if let Kind::Call(_, given) = &x.kind
                    && matches!(method, "has" | "get" | "delete" | "lastIndexOf")
                {
                    given.iter().skip(1).try_for_each(|x| self.not_told(x))?;
                }
                Ok(x)
            }
            None => self.no_method(&on.ty, method, m.span),
        }
    }

    pub(crate) fn library_named(
        &mut self,
        name: &'s str,
        (on, m): (Expr, &'s StaticMemberExpression<'s>),
        c: &'s CallExpression<'s>,
        args: &Args<'s>,
        exp: Option<&Ty>,
    ) -> C<Expr> {
        let called = Called {
            name,
            types: c.type_arguments.as_deref(),
            args,
            on: Some((on, &m.object)),
            span: c.span,
        };
        self.library_function(called, exp)
    }

    pub(crate) fn library_function(&mut self, called: Called<'_, 's>, exp: Option<&Ty>) -> C<Expr> {
        let Called {
            name,
            types,
            args,
            on,
            span,
        } = called;
        let around = Around {
            on: on.as_ref().map(|(on, _)| on),
            exp,
        };
        let (target, mut early) = self.generic_call(name, types, args, around, span)?;
        let Target::Func(func) = target else {
            unreachable!("the library is part of the program")
        };
        let sig = self.target_sig(target);
        let gives = self.result_of(target)?;
        let own = usize::from(on.is_some());
        let whole = &sig.params[own..];
        if walks(name) {
            self.walked_as(&mut early, &whole[0]);
        }
        let given: Vec<Ty> = whole
            .iter()
            .enumerate()
            .map(|(i, p)| match p {
                Ty::Null(t, Nil::Missing) if i < args.plain.len() => (**t).clone(),
                p => p.clone(),
            })
            .collect();
        for ((a, p), x) in args.plain.iter().zip(&given).zip(&mut early) {
            if let Some(code) = self.tests(a, p)
                && let Ty::Fn(k) = p
            {
                *x = Some(self.test_value(code, *k)?);
            }
        }
        let declared = self.gfns[name].code.params();
        let names = Rc::clone(&self.gfns[name].params.names);
        let mut inside = vec![];
        for (i, a) in args.plain.iter().enumerate() {
            let Some(p) = declared.items.get(i + own) else {
                break;
            };
            let t = p.type_annotation.as_ref().map(|t| &t.type_annotation);
            match (unparen(a), t) {
                (_, Some(t)) if self.text(t.span()) == Num::I64.name() => {
                    early[i] = Some(self.place_as(a)?);
                }
                (Expression::ObjectExpression(o), Some(t)) if param_named(t, &names).is_none() => {
                    inside.push(o.span);
                }
                _ => {}
            }
        }
        if let Some((on, object)) = &on
            && self.changes(&sig.params[0])
        {
            self.change_ok(object)?;
            self.writable(object, &on.ty)?;
        }
        let fills = self.fills_of(target).map(|f| f[own..].into());
        let shown = format!("`{}`", call_name(name));
        let was = std::mem::replace(&mut self.counts_in, inside);
        let to = Callee::value(&shown, fills.as_ref(), &given);
        let rest = self.arguments(&to, args, early, span);
        self.counts_in = was;
        let rest = match rest {
            Ok(rest) => rest.values,
            Err(f) => match &on {
                Some((on, object)) if self.wider_parts((name, *object), &on.ty, args) => {
                    return Ok(self.assumed(&gives.ty, span));
                }
                _ => return Err(f),
            },
        };
        let on = on.map(|(on, _)| self.convert(on, &sig.params[0]));
        let rest = rest.into_iter().zip(whole);
        let rest = rest.map(|(x, p)| self.convert(x, p));
        let out = on.into_iter().chain(rest).collect();
        Ok(Expr::new(Kind::Call(func, out), gives.ty, span).with(gives.known))
    }

    fn walked_as(&mut self, early: &mut [Option<Expr>], list: &Ty) {
        let want = Fact::element(list).ty;
        if let Some(first) = early.first_mut()
            && let Some(x) = first.take()
        {
            let fits = match &x.ty {
                Ty::Array(el, ..) => self.t.assignable(el, &want),
                _ => false,
            };
            *first = Some(if fits { self.elements_as(x, &want) } else { x });
        }
    }

    fn changes(&self, receiver: &Ty) -> bool {
        match self.t.own(receiver) {
            Some(own) => !own.seal.readonly(),
            None => matches!(receiver, Ty::Array(..)) && !receiver.readonly(),
        }
    }

    fn tests(&self, a: &'s Expression<'s>, p: &Ty) -> Option<Code<'s>> {
        let (Expression::ArrowFunctionExpression(f), Ty::Fn(k)) = (unparen(a), p) else {
            return None;
        };
        let code = Code::Arrow(f, None);
        let tests = self.t.fns[*k].ret == Ty::Bool && code.ret().is_none() && !code.asy();
        tests.then_some(code)
    }

    pub(crate) fn array_static(
        &mut self,
        c: &'s CallExpression<'s>,
        m: &'s StaticMemberExpression<'s>,
        args: &Args<'s>,
        exp: Option<&Ty>,
    ) -> C<Expr> {
        if self.is_list_test(c)? {
            let Test { x, yes, no } = self.list_test(c)?;
            self.f().flow = self.join(yes, no);
            return Ok(x);
        }
        if let Some(text) = self.characters(c, args)? {
            return Ok(text);
        }
        let made = match args.plain.first().map(|a| unparen(a)) {
            Some(Expression::ObjectExpression(_)) => "from",
            _ if args.plain.len() == 1 => "copy",
            _ => "map",
        };
        let name = match m.property.name.as_str() {
            "from" => self.library_fn("Array$from", made),
            _ => None,
        };
        if made == "from" && name.is_some() {
            self.makes_each(c, args)?;
        }
        let Some(name) = name else {
            return fail(
                m.span,
                "known-name",
                format!(
                    "`Array` has no `{}` here: it has `Array.from` and `Array.isArray`",
                    m.property.name
                ),
            );
        };
        let called = Called {
            name,
            types: c.type_arguments.as_deref(),
            args,
            on: None,
            span: c.span,
        };
        self.library_function(called, exp)
    }

    fn characters(&mut self, c: &'s CallExpression<'s>, args: &Args<'s>) -> C<Option<Expr>> {
        let Some(first) = args.plain.first().map(|a| unparen(a)) else {
            return Ok(None);
        };
        if matches!(first, Expression::ObjectExpression(_)) {
            return Ok(None);
        }
        let Some(text) = self.tried(|s| s.expr(first, None)) else {
            return Ok(None);
        };
        if self.t.tuple(&text.ty).is_some() && args.plain.len() > 1 {
            return self.copied_first(first.span(), "");
        }
        if !matches!(text.ty, Ty::Str | Ty::Lits(_)) {
            return Ok(None);
        }
        let Some(change) = args.plain.get(1) else {
            return self.characters_of(text).map(Some);
        };
        let (s, f) = (self.text(first.span()), self.text(change.span()));
        let list = format!("[...{s}].map({f})");
        fail_fix(
            c.span,
            PLACES,
            format!(
                "`Array.from` changes the values of a list, and this is a string: take its characters first, `{list}`"
            ),
            Some((c.span, list)),
        )
    }

    pub(crate) fn listed(&mut self, x: Expr) -> C<Expr> {
        self.first_listed(x, None)
    }

    pub(crate) fn first_listed(&mut self, x: Expr, most: Option<usize>) -> C<Expr> {
        let x = self.own_walk(x)?;
        match x.ty {
            Ty::Str | Ty::Lits(_) => self.characters_of(x),
            _ if self.walkable(&x.ty) => self.walked_list(x, most),
            _ if self.t.record(&x.ty).is_some() => self.no_list(&x, "entries"),
            _ => Ok(x),
        }
    }

    fn no_list<T>(&self, x: &Expr, part: &str) -> C<T> {
        let list = format!("Object.{part}({})", self.text(x.span));
        fail_fix(
            x.span,
            "object-spread",
            format!("{} is not a list, and `{list}` is one", self.name(&x.ty)),
            Some((x.span, list)),
        )
    }

    pub(crate) fn spread_list(&mut self, x: Expr) -> C<Expr> {
        if self.t.record(&x.ty).is_some() {
            return self.no_list(&x, "values");
        }
        let x = self.listed(x)?;
        match &x.ty {
            Ty::Array(..) => Ok(x),
            Ty::Null(..) => self.maybe_null(&x.ty, x.span),
            t @ Ty::Param(_) => self.any_type(t, "is no list", "unknown[]", x.span),
            t => fail(x.span, "object-spread", spreads_arrays(&self.name(t))),
        }
    }

    pub(crate) fn characters_of(&mut self, text: Expr) -> C<Expr> {
        let span = text.span;
        if let Kind::Str(t) = &text.kind {
            let each = t.chars().map(|c| {
                let one = Expr::new(Kind::Str(c.to_string()), Ty::Str, span);
                Piece::One(one)
            });
            let kind = Kind::Array(each.collect());
            return Ok(Expr::new(kind, Ty::arr(Ty::Str), span));
        }
        if self.in_const {
            return not_constant(span);
        }
        let text = self.convert(text, &Ty::Str);
        let made = self.inst_fn(CHARACTERS, vec![], span)?;
        let Target::Func(func) = made else {
            unreachable!("the library is part of the program")
        };
        let kind = Kind::Call(func, vec![text]);
        Ok(Expr::new(kind, Ty::arr(Ty::Str), span))
    }

    fn makes_each(&self, c: &'s CallExpression<'s>, args: &Args<'s>) -> C<()> {
        let [_, make, ..] = args.plain[..] else {
            return fail(
                c.span,
                PLACES,
                format!(
                    "`Array.from` makes a new list from a length and a function that gives each value: `Array.from({}, (_, i) => ...)`",
                    self.text(args.plain[0].span()),
                ),
            );
        };
        self.place_unread(make)
    }

    fn place_unread(&self, make: &'s Expression<'s>) -> C<()> {
        let Expression::ArrowFunctionExpression(f) = unparen(make) else {
            return Ok(());
        };
        let nothing = f.params.items.first().map(|p| &p.pattern);
        if let Some(BindingPattern::BindingIdentifier(b)) = nothing
            && let Some(sym) = b.symbol_id.get()
            && !self.scoping.get_resolved_reference_ids(sym).is_empty()
        {
            return fail(
                b.span,
                PLACES,
                format!(
                    "`{}` is what the place held before, and a new place holds nothing: use the index, `(_, i) => ...`",
                    b.name
                ),
            );
        }
        Ok(())
    }

    pub(crate) fn makes_from(&mut self, c: &'s CallExpression<'s>) -> C<bool> {
        let Expression::StaticMemberExpression(m) = unparen(&c.callee) else {
            return Ok(false);
        };
        Ok(m.property.name == "from" && self.space_of(&m.object)? == Some("Array"))
    }

    pub(crate) fn listed_from(
        &mut self,
        from: &'s Expression<'s>,
        make: &'s Expression<'s>,
        span: Span,
    ) -> C<Expr> {
        if !matches!(unparen(from), Expression::ObjectExpression(_)) {
            let x = self.expr(from, None)?;
            return self.listed(x);
        }
        self.place_unread(make)?;
        let name = self
            .library_fn("Array$from", "_places")
            .expect("the word `from` brings the part in");
        let args = Args::given(vec![from]);
        let called = Called {
            name,
            types: None,
            args: &args,
            on: None,
            span,
        };
        self.library_function(called, None)
    }

    pub(crate) fn new_list(&mut self, e: &'s Expression<'s>) -> C<Option<&'s NewExpression<'s>>> {
        let Expression::NewExpression(x) = unparen(e) else {
            return Ok(None);
        };
        let Expression::Identifier(id) = &x.callee else {
            return Ok(None);
        };
        Ok(self.is_array(id)?.then_some(&**x))
    }

    pub(crate) fn unfilled(&mut self, x: &'s NewExpression<'s>, exp: Option<&Ty>) -> C<Expr> {
        let args = Args::of(&x.arguments);
        let [n] = args.plain[..] else {
            let from = x.callee.span().end;
            let listed = self.text(Span::new(from, x.span.end));
            let held = listed.find('(').map_or("", |at| &listed[at + 1..]);
            let list = format!("[{}]", held.trim_end_matches(')').trim());
            return fail_fix(
                x.span,
                PLACES,
                format!("a new list with these values is `{list}`"),
                Some((x.span, list)),
            );
        };
        let asked = exp.and_then(|t| match t.there() {
            Ty::Array(el, ..) => Some((**el).clone()),
            _ => None,
        });
        let own = match x.type_arguments.as_deref() {
            Some(types) => match &self.written_types(types)?[..] {
                [one] if *one != Ty::Void => Some(one.clone()),
                _ => {
                    return fail(
                        types.span,
                        "type-argument-count",
                        "a list holds one type: `new Array<string>(n)`",
                    );
                }
            },
            None => asked.clone(),
        };
        let Some(own) = own else {
            return fail(
                x.span,
                PLACES,
                format!(
                    "say what the list holds: `new Array<string>({})`, whose places are `null` until they are set",
                    self.text(n.span())
                ),
            );
        };
        if asked.is_some_and(|el| el.nil().is_none() && el != Ty::Unknown) {
            return self.places_unset(x, n, &own);
        }
        let el = own.or_null();
        let count = self.place_as(n)?;
        let none = Expr::new(Kind::Null, el.clone(), x.span);
        let Target::Func(func) = self.inst_fn(NEW_LIST[0], vec![el.clone()], x.span)? else {
            unreachable!("the library is part of the program")
        };
        let kind = Kind::Call(func, vec![count, none]);
        let mut made = Expr::new(kind, Ty::arr(el), x.span);
        self.counted_first(&mut made, n.span())?;
        Ok(made)
    }

    fn places_unset<T>(&self, x: &NewExpression<'s>, n: &'s Expression<'s>, own: &Ty) -> C<T> {
        let n = self.text(n.span());
        fail(
            x.span,
            PLACES,
            format!(
                "the places of `new Array` are `null` until they are set, and each place of this list holds {}: fill them at once, `{}.fill(...)`, make each one, `Array.from({{ length: {n} }}, (_, i) => ...)`, start from `[]` and `push`, or say that a place may hold nothing, `({} | null)[]`",
                self.name(own),
                self.text(x.span),
                self.name(own),
            ),
        )
    }

    pub(crate) fn is_array(&mut self, id: &'s IdentifierReference<'s>) -> C<bool> {
        Ok(id.name == "Array" && self.class_named("Array").is_none() && !self.hidden(id)?)
    }

    pub(crate) fn filled_list(
        &mut self,
        c: &'s CallExpression<'s>,
        x: &'s NewExpression<'s>,
        args: &Args<'s>,
        exp: Option<&Ty>,
    ) -> C<Expr> {
        let (len, value) = (Args::of(&x.arguments), args.counted()?);
        let ([len], [value]) = (len.counted()?, value) else {
            return fail(
                c.span,
                PLACES,
                "a list made with `new Array` takes its length, and `fill` the one value that goes in every place: `new Array(n).fill(0)`",
            );
        };
        let name = self
            .library_fn("Array$fill", "new")
            .expect("the library fills a new list");
        let called = Called {
            name,
            types: x.type_arguments.as_deref(),
            args: &Args::given(vec![len, value]),
            on: None,
            span: c.span,
        };
        let mut made = self.library_function(called, exp)?;
        self.counted_first(&mut made, len.span())?;
        let el = Fact::element(&made.ty).ty;
        self.fills_apart(&el, value, Some((x, c.span)))?;
        Ok(made)
    }

    fn counted_first(&mut self, made: &mut Expr, at: Span) -> C<()> {
        let Kind::Call(_, args) = &mut made.kind else {
            unreachable!("a function of the library is called")
        };
        let count = std::mem::replace(&mut args[0], Expr::new(Kind::Bool(false), Ty::Bool, at));
        args[0] = match count.kind {
            Kind::Int(n) if n >= 0 => count,
            _ => self.called_part("Array", "fill$count", vec![count], Ty::I64, at)?,
        };
        Ok(())
    }

    fn wider_parts(
        &mut self,
        (name, on): (&str, &'s Expression<'s>),
        ty: &Ty,
        args: &Args<'s>,
    ) -> bool {
        let el = Origin::of(on).element();
        let parts = match (ty, self.t.own(ty)) {
            (Ty::Array(..), _) => vec![(el, Fact::element(ty).ty)],
            (_, Some(own)) if name.strip_prefix(PREFIX) == Some("Map$set") => {
                let of = |i: usize| (el.field(&i.to_string()), own.args[i].clone());
                vec![of(0), of(1)]
            }
            (_, Some(own)) if name.strip_prefix(PREFIX) == Some("Set$add") => {
                vec![(el, own.args[0].clone())]
            }
            _ => return false,
        };
        if !parts.iter().any(|(_, t)| t.there().int().is_some()) {
            return false;
        }
        let last = parts.len() - 1;
        let mut given = args.after(0).enumerate();
        given.any(|(i, (a, spread))| {
            let own = self.tried(|s| {
                let x = s.expr(a, None)?;
                Ok(if spread {
                    Fact::element(&s.spread_list(x)?.ty).ty
                } else {
                    x.ty
                })
            });
            let (from, el) = &parts[i.min(last)];
            own.is_some_and(|own| self.widen(from, el, &own))
        })
    }

    pub(crate) fn compared_elements(
        &self,
        el: &Ty,
        (method, some): (&str, &str),
        m: &'s StaticMemberExpression<'s>,
        (x, span): (Option<&Expression<'s>>, Span),
    ) -> C<()> {
        let list = self.text(m.object.span());
        if !self.t.compared(&self.t.bound(el)) {
            return fail(
                span,
                SEARCH,
                format!(
                    "{method} does not compare {}: say what matches, `{list}.{some}(x => ...)`",
                    self.name(el),
                ),
            );
        }
        let Some((x, what)) = x.and_then(|x| Some((x, made_here(x)?))) else {
            return Ok(());
        };
        fail(
            span,
            SEARCH,
            format!(
                "`{}` makes a new {what}, which no list holds yet: say what matches, `{list}.{some}(x => ...)`",
                self.text(x.span()),
            ),
        )
    }

    pub(crate) fn fills_apart(
        &self,
        el: &Ty,
        value: &'s Expression<'s>,
        list: Option<(&NewExpression<'s>, Span)>,
    ) -> C<()> {
        let el = el.there();
        let shared = matches!(
            el,
            Ty::Struct(..) | Ty::Union(..) | Ty::Cases(..) | Ty::Array(..)
        );
        if !shared || el.readonly() || matches!(unparen(value), Expression::NullLiteral(_)) {
            return Ok(());
        }
        let text = self.text(value.span());
        let body = if text.starts_with('{') {
            format!("({text})")
        } else {
            text.to_owned()
        };
        let types = list.and_then(|(x, _)| x.type_arguments.as_ref());
        let types = types.map_or("", |t| self.text(t.span));
        let n = list.and_then(|(x, _)| x.arguments.first());
        let n = n.map_or("n", |n| self.text(n.span()));
        let each = format!("Array.from{types}({{ length: {n} }}, () => {body})");
        let msg = format!(
            "`fill` would put the same {} in every place, so a change to one would show in all: make one for each, `{each}`",
            self.name(el),
        );
        let fix = list.map(|(_, whole)| (whole, each));
        fail_fix(value.span(), "fill-shares-nothing", msg, fix)
    }

    fn key_call(&mut self, args: Counted<'_, 's>) -> C<Expr> {
        let x = self.expr(args[0], None)?;
        let (ty, known) = (x.ty.clone(), x.known.clone());
        let float = |t: &Ty| t.num().is_some_and(Num::is_float);
        if !self.t.parts(ty.there()).iter().any(float) {
            return Ok(x);
        }
        let span = x.span;
        Ok(Expr::new(Kind::Lib(Lib::Key, vec![x]), ty, span).with(known))
    }

    fn found_in(&mut self, args: Counted<'_, 's>, span: Span) -> C<Expr> {
        let mut out = vec![];
        for a in args {
            let x = self.expr(a, None)?;
            out.push(if x.ty == Ty::NullLit {
                self.convert(x, &Ty::arr(Ty::I64).or_null())
            } else {
                x
            });
        }
        if self.gfns.contains_key(ANY_FOUND) {
            let Target::Func(func) = self.inst_fn(ANY_FOUND, vec![], span)? else {
                unreachable!("the library is part of the program")
            };
            return Ok(Expr::new(Kind::Call(func, out), Ty::Bool, span));
        }
        let pattern = out.remove(0);
        out.insert(0, self.pattern_id(pattern));
        Ok(Expr::new(Kind::Lib(Lib::Found, out), Ty::Bool, span))
    }

    fn given_as(&mut self, c: &'s CallExpression<'s>, args: Counted<'_, 's>) -> C<Expr> {
        let call = self.expr(args[0], None)?;
        let types = c.type_arguments.as_ref();
        let ty = self.resolve(&types.expect("the library names the type").params[0])?;
        Ok(given(call, ty))
    }

    pub(crate) fn library_call(
        &mut self,
        c: &'s CallExpression<'s>,
        name: &str,
        args: Counted<'_, 's>,
    ) -> C<Option<Expr>> {
        if let Some((host, ret)) = self.host_time(name, c.span)? {
            let mut out = vec![];
            for a in args {
                out.push(self.expr(a, None)?);
            }
            return Ok(Some(Expr::new(Kind::Host(host, out), ret, c.span)));
        }
        let way = match name {
            "tsw$readJson" => Some(Way::Read),
            "tsw$jsonName" => Some(Way::Name),
            "tsw$writeJson" => Some(Way::Write),
            _ => None,
        };
        if let Some(way) = way {
            return self.json_call(c, way, args).map(Some);
        }
        let (lib, gives) = match name {
            "tsw$nothing" => return Ok(Some(Expr::new(Kind::Null, Ty::Unknown, c.span))),
            "tsw$at" => (Lib::At, None),
            "tsw$put" => (Lib::Put, Some(Ty::Void)),
            "tsw$resize" => (Lib::Resize, Some(Ty::Void)),
            "tsw$copy" => (Lib::Copy, Some(Ty::Void)),
            "tsw$bytes" => (Lib::Bytes(ByteOp::Length), Some(Ty::I64)),
            "tsw$find" => (Lib::Bytes(ByteOp::Find), Some(Ty::I64)),
            "tsw$holds" => (Lib::Bytes(ByteOp::Holds), Some(Ty::Bool)),
            "tsw$place" => (Lib::Bytes(ByteOp::Place), Some(Ty::I64)),
            "tsw$units" => (Lib::Bytes(ByteOp::Units), Some(Ty::I64)),
            "tsw$cut" => (Lib::Bytes(ByteOp::Cut), Some(Ty::Str)),
            "tsw$code" => (Lib::Bytes(ByteOp::Code), Some(Ty::I64)),
            "tsw$byte" => (Lib::Bytes(ByteOp::Byte), Some(Ty::I64)),
            "tsw$char" => (Lib::Bytes(ByteOp::Char), Some(Ty::Str)),
            "tsw$written" => (Lib::Bytes(ByteOp::Written), Some(Ty::Str)),
            "tsw$byteList" => (Lib::Bytes(ByteOp::Listed), Some(Ty::arr(Ty::Num(Num::U8)))),
            "tsw$isUtf8" => (Lib::Bytes(ByteOp::IsUtf8), Some(Ty::Bool)),
            "tsw$hash" => (Lib::Hash, Some(Ty::Num(Num::I32))),
            "tsw$same" => (Lib::Same, Some(Ty::Bool)),
            "tsw$bits" => (Lib::ToBits, Some(Ty::I64)),
            "tsw$real" => (Lib::FromBits, Some(Ty::F64)),
            "tsw$word" => (Lib::OrderWord, Some(Ty::I64)),
            "tsw$half" => (Lib::OrderHalf, Some(Ty::I64)),
            "tsw$rank" => (Lib::Rank, Some(Ty::I64)),
            "tsw$found" => return self.found_in(args, c.span).map(Some),
            "tsw$foundBy" => (Lib::Found, Some(Ty::Bool)),
            "tsw$resume" => (Lib::Resume, Some(Ty::Void)),
            "tsw$byPlace" => {
                let key = self.expr(args[0], None)?;
                let yes = self.t.by_place(&key.ty);
                let known = Known::one(Value::Bool(yes));
                let x = Expr::new(Kind::Bool(yes), Ty::Bool, c.span);
                return Ok(Some(x.with(Some(known))));
            }
            "tsw$queue" => {
                let queue = self.library_object("Queue", c.span)?;
                (Lib::Turns, Some(queue.or_null()))
            }
            "tsw$queued" => (Lib::Turn, Some(Ty::Void)),
            "tsw$answer" => (Lib::Answer, Some(Ty::Void)),
            "tsw$answered" => (Lib::Answered, Some(Ty::I64)),
            "tsw$wake" => (Lib::Wake, Some(Ty::Void)),
            "tsw$begin" => return Ok(Some(self.begun(args[0])?.0)),
            "tsw$hasForm" => return self.form_call(c, args).map(Some),
            "tsw$gave" => return self.given_as(c, args).map(Some),
            "tsw$spend" => (Lib::Spend, Some(Ty::Void)),
            "tsw$characters" => {
                let text = Kind::Str(CHARACTER_TABLE.to_owned());
                return Ok(Some(Expr::new(text, Ty::Str, c.span)));
            }
            "tsw$forget" => (Lib::Forget, Some(Ty::Void)),
            "tsw$key" => return self.key_call(args).map(Some),
            _ => return Ok(None),
        };
        let mut out: Vec<Expr> = vec![];
        for a in args {
            if lib == Lib::Put && out.len() == 2 {
                let element = Fact::element(&out[0].ty).ty;
                let x = self.expr(a, Some(&element))?;
                out.push(self.fit(x, &element, a.span())?);
                continue;
            }
            let x = self.expr(a, None)?;
            if lib == Lib::Rank {
                let keys = x.ty.clone().held_to(x.known.as_ref());
                out.push(x.for_key(&keys));
                continue;
            }
            let key = matches!(lib, Lib::Hash | Lib::Same);
            if x.ty == Ty::NullLit {
                out.push(self.convert(x, &Ty::arr(Ty::I64).or_null()));
                continue;
            }
            out.push(if !key && x.ty.int().is_some() {
                self.fit(x, &Ty::I64, a.span())?
            } else {
                x
            });
        }
        let gives = gives.map_or_else(|| Fact::element(&out[0].ty), Fact::bare);
        let made = Expr::new(Kind::Lib(lib, out), gives.ty, c.span);
        Ok(Some(made.with(gives.known)))
    }
}

#[cfg(test)]
mod tests {
    use oxc_allocator::Allocator;
    use oxc_parser::Parser;
    use oxc_semantic::SemanticBuilder;
    use oxc_span::{SourceType, Span};

    use super::super::{Check, Input};
    use crate::compiler::deep_stack;
    use crate::{leaves, library};

    #[test]
    fn every_function_compiles() {
        let src = library::whole_text();
        let wrong: Vec<String> = deep_stack(false, &|| wrong_in(&src));
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    fn wrong_in(src: &str) -> Vec<String> {
        let alloc = Allocator::default();
        let ret = Parser::new(&alloc, src, SourceType::ts().with_module(true)).parse();
        let sem = SemanticBuilder::new()
            .with_build_nodes(true)
            .build(&ret.program);
        let sharing = leaves::share(&sem.semantic);
        let input = Input {
            src,
            alloc: &alloc,
            scoping: sem.semantic.scoping(),
            sharing: &sharing,
            entry_from: 0,
            spelling: &crate::files::Spelling::default(),
            library_from: 0,
            world: None,
        };
        let mut cx = Check::new(&input, [].into(), [].into());
        cx.program(&ret.program);
        let plain = cx.gfns.iter().filter(|(_, f)| f.params.names.is_empty());
        let mut names: Vec<&str> = plain.map(|(n, _)| *n).collect();
        names.sort_unstable();
        assert!(names.len() > 500, "only {} functions", names.len());
        for name in names {
            let made = cx.inst_fn(name, vec![], Span::default());
            cx.told(made);
        }
        cx.run_jobs();
        cx.diags.iter().map(ToString::to_string).collect()
    }
}
