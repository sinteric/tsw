use oxc_ast::ast::{ComputedMemberExpression, Expression, NewExpression, StaticMemberExpression};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind, Lib, StrOp, Target};
use crate::known::{Known, Value};
use crate::library::shown;
use crate::syntax::{ident_of, unparen};
use crate::types::{Nil, Ro, Ty};

use super::accessors::plain;
use super::elsewhere::no_class;
use super::flow::Fact;
use super::inherit::{ERROR, JS_ERRORS};
use super::lends::Callee;
use super::regex::PATTERN;
use super::resolve::Alias;
use super::rest::Args;
use super::targs::Early;
use super::{C, Check, Fail, fail, fail_fix};

pub(crate) fn not_null(t: &Ty) -> &'static str {
    if t.may_be_missing() {
        "!= null"
    } else {
        "!== null"
    }
}

pub(crate) fn nothing(t: &Ty) -> &'static str {
    if t.may_be_missing() {
        "missing"
    } else {
        "null"
    }
}

impl<'s> Check<'s> {
    pub(crate) fn field(&mut self, ot: &Ty, name: &str, span: Span) -> C<(usize, Ty)> {
        if self.t.own(ot).is_some() && !self.in_library(span) && !self.date_field(ot, name) {
            return self.hidden_field(ot, name, span);
        }
        if self.record_here(ot, span).is_some() {
            return self.not_in_record(ot, name, span);
        }
        let ids = match ot {
            Ty::Struct(..) | Ty::Union(..) | Ty::Cases(..) => self.t.members(ot),
            t if self.holds_unknown(t) => return self.unknown_member(name, span),
            Ty::Null(..) => {
                let on = self.text(span).strip_suffix(name);
                let on = on.and_then(|on| on.strip_suffix('.')).unwrap_or_default();
                let on = Span::new(span.start, span.start + on.len() as u32);
                return self.null_part(ot, span, on);
            }
            Ty::Mix(..) => return self.parts_at(ot, name, span),
            _ => return self.no_field(ot, name, span),
        };
        let at: Vec<Option<usize>> = ids.iter().map(|i| self.t.field_named(*i, name)).collect();
        if at.iter().all(Option::is_none) {
            return self.no_field(ot, name, span);
        }
        let mut ty = None;
        for (i, p) in ids.iter().zip(&at) {
            let own = p.map(|p| self.t.field(*i, p).1.clone());
            ty = match (own, ty) {
                (None, _) => return self.not_in_all(ot, name, span),
                (own, None) => own,
                (Some(own), Some(ty)) => Some(match self.either_part(&ty, &own) {
                    Some(t) => t,
                    None => return self.not_in_all(ot, name, span),
                }),
            };
        }
        let (Some(p), Some(ty)) = (at[0], ty) else {
            unreachable!("an object type has a member")
        };
        if ty == Ty::Void {
            return self.typed_by(name, ids[0], span);
        }
        let ty = if ot.parts_readonly() { ty.deep() } else { ty };
        Ok((p, ty))
    }

    fn either_part(&mut self, a: &Ty, b: &Ty) -> Option<Ty> {
        match (a, b) {
            (a, b) if a == b => Some(a.clone()),
            (Ty::Null(a, n), Ty::Null(b, m)) => {
                self.either_part(a, b).map(|t| t.or(Some(n.or(*m))))
            }
            (Ty::Null(a, n), b) | (b, Ty::Null(a, n)) if b.is_ptr() => {
                self.either_part(a, b).map(|t| t.or(Some(*n)))
            }
            (Ty::Lits(a), Ty::Lits(b)) => Some(self.both_lits(*a, *b)),
            (Ty::Is(_) | Ty::Bool, Ty::Is(_) | Ty::Bool) => Some(Ty::Bool),
            (a, b) if self.t.stored_alike(b, a) => Some(a.clone()),
            (a, b) if self.t.stored_alike(a, b) => Some(b.clone()),
            (a, b) => self.t.joined(a, b),
        }
    }

    pub(crate) fn not_in_all<T>(&self, ot: &Ty, name: &str, span: Span) -> C<T> {
        let (Ty::Union(u, _) | Ty::Cases(u, _, _)) = ot else {
            unreachable!("one object type has the field or not")
        };
        let all = self.t.members(ot);
        let whole = self.name(ot);
        let has = |i: &usize| self.t.field_named(*i, name).is_some();
        let def = &self.t.unions[*u];
        let split = def.variants.iter().any(|v| self.t.whole(*v) != *v);
        let why = if all.iter().all(has) {
            format!("`{name}` has another type in each member of {whole}")
        } else if let Some(v) = self.t.cases_of(*u, |st| has(&st)).first().filter(|_| split) {
            let (tag, kind) = (&def.tag, self.t.kind_shown(*u, *v));
            return fail(
                span,
                "check-kind-first",
                format!(
                    "only some members of {whole} have `{name}`: ask for one that does, `.{tag} === {kind}`, or write a `switch` on `.{tag}`"
                ),
            );
        } else {
            format!("only some members of {whole} have `{name}`")
        };
        let how = match def.told.iter().any(|told| told == name) {
            true => format!("test which it is with `\"{name}\" in x`"),
            false => self.t.how_to_tell(*u),
        };
        fail(span, "check-kind-first", format!("{why}: {how} first"))
    }

    fn not_in_record<T>(&self, ot: &Ty, name: &str, span: Span) -> C<T> {
        fail(
            span,
            "known-field",
            format!(
                "{} is read by its keys, one at a time: `const x = r.{name}`",
                self.name(ot)
            ),
        )
    }

    pub(crate) fn whole_class(&self, t: &Ty) -> C<()> {
        let class = match t {
            Ty::Struct(st, _) => self.t.structs[*st].cls,
            _ => None,
        };
        match class {
            Some(c) if self.t.classes[c].half_read => Err(Fail::Told),
            _ => Ok(()),
        }
    }

    pub(crate) fn no_field<T>(&self, ot: &Ty, name: &str, span: Span) -> C<T> {
        self.whole_class(ot)?;
        fail(
            span,
            "known-field",
            format!(
                "{} has no field `{name}`{}{}",
                self.name(ot),
                self.on_class(ot, name),
                self.by_key(ot)
            ),
        )
    }

    pub(crate) fn on_class(&self, ot: &Ty, name: &str) -> String {
        let whole = self.name(ot);
        let own = format!("{}.{name}", whole.split('<').next().unwrap_or(&whole));
        if self.t.class_of(ot).is_some() && self.taken(&own) {
            return format!(": it is static, so it is read from the class, `{own}`");
        }
        String::new()
    }

    pub(crate) fn maybe_null<T>(&self, t: &Ty, span: Span) -> C<T> {
        self.null_part(t, span, span)
    }

    fn null_part<T>(&self, t: &Ty, span: Span, on: Span) -> C<T> {
        if self.holds_unknown(t) {
            return self.one_part_first(t, span);
        }
        let msg = format!(
            "{} may be {}: {}",
            self.name(t),
            nothing(t),
            self.how_to_check(t, span)
        );
        self.fail_marked((span, "index-is-nullable"), &msg, on)
    }

    pub(crate) fn has_method(&self, ot: &Ty, name: &str) -> bool {
        self.t
            .class_of(ot)
            .is_some_and(|c| self.method_of(c, name).is_some())
            || self.has_generic(ot, name)
    }

    pub(crate) fn has_generic(&self, ot: &Ty, name: &str) -> bool {
        let class = self.t.class_of(ot);
        class.is_some_and(|c| self.generic_of(c, name).is_some())
    }

    pub(crate) fn private_ok(&self, ot: &Ty, name: &str, span: Span) -> C<()> {
        let Some(ci) = self.t.class_of(ot) else {
            return Ok(());
        };
        let class = &self.t.classes[ci];
        let fields = &self.t.structs[class.st].fields;
        let owner = match fields.iter().position(|(n, _)| n == name) {
            Some(p) => class.private[p].then_some(class.owner[p]),
            None => {
                let plain = self.method_of(ci, name).map(|(c, m)| (c, m.private));
                let own = plain.or_else(|| self.generic_of(ci, name).map(|(c, m)| (c, m.private)));
                own.filter(|(_, private)| *private).map(|(c, _)| c)
            }
        };
        if let Some(own) = owner.filter(|c| !self.inside(*c, span)) {
            return fail(
                span,
                "private-stays-inside",
                format!(
                    "`{}` is private to {}",
                    plain(name),
                    self.name(&self.class_ty(own))
                ),
            );
        }
        Ok(())
    }

    pub(crate) fn inside(&self, class: usize, span: Span) -> bool {
        self.t.classes[class].at.contains_inclusive(span)
    }

    pub(crate) fn object_of(&mut self, m: &'s StaticMemberExpression<'s>) -> C<Expr> {
        let Expression::ThisExpression(t) = unparen(&m.object) else {
            let on = self.expr(&m.object, None)?;
            let on = if m.optional {
                self.cut(on, &m.object, ".")?
            } else {
                on
            };
            let on = self.apparent(on);
            self.has_name(&on.ty, m.property.name.as_str(), m.span)?;
            return Ok(on);
        };
        if m.optional {
            return self.no_cut("`this`", t.span, ".");
        }
        let name = m.property.name.as_str();
        let me = self.this_value(t.span)?;
        if self.has_method(&me.ty, name)
            || self.has_accessor(&me.ty, name)
            || self.fr().runs_whole.contains(&name)
        {
            self.this_ready(t.span)?;
        }
        if self.fr().flow.is_unset(name) {
            return fail(
                m.span,
                "field-set-before-read",
                format!(
                    "`this.{name}` is read before the constructor sets it: assign `this.{name} = ...` first, or give the field a value where it is declared"
                ),
            );
        }
        Ok(me)
    }

    pub(crate) fn static_member(
        &mut self,
        m: &'s StaticMemberExpression<'s>,
        exp: Option<&Ty>,
    ) -> C<Expr> {
        if let Some(x) = self.constant_of(m, exp)? {
            return Ok(x);
        }
        self.date_value(m)?;
        let on = self.object_of(m)?;
        self.member_of(on, m)
    }

    pub(crate) fn member(&mut self, on: Expr, name: &str, span: Span) -> C<Expr> {
        let on = self.apparent(on);
        self.has_name(&on.ty, name, span)?;
        if let Some(own) = self.record_here(&on.ty, span) {
            return self.record_member(&own, on, name, span);
        }
        if name == "length" && matches!(on.ty, Ty::Str | Ty::Lits(_) | Ty::Array(..)) {
            let on = match on.ty {
                Ty::Lits(_) => self.convert(on, &Ty::Str),
                _ => on,
            };
            if self.told_from(&on).is_some() {
                return Ok(self.told_length(on));
            }
            let count = on.ty.spots().map(|s| s.len() as f64);
            let known = count.map(|n| Known::of(vec![Value::num(n)], false));
            let kind = Kind::Lib(Lib::Length, vec![on]);
            return Ok(Expr::new(kind, Ty::I64, span).with(known));
        }
        if name == "length"
            && let Some((st, _)) = self.t.tuple(&on.ty)
        {
            let n = self.t.fields(st).len();
            let known = Known::of(vec![Value::num(n as f64)], false);
            let kind = Kind::Int(n as i128);
            return Ok(Expr::new(kind, Ty::I64, span).with(Some(known)));
        }
        if let Some(kind) = self.dated(&on.ty).filter(|_| !self.in_library(span)) {
            return self.date_member(kind, on, name, span);
        }
        if let Some(kind) = self.patterned(&on.ty).filter(|_| !self.in_library(span)) {
            return self.pattern_member(kind, on, name, span);
        }
        if name == "size" && self.has_size(&on.ty) {
            return self.own_size(on, span);
        }
        if self.has_accessor(&on.ty, name) {
            return self.got(on, name, span);
        }
        let on = match self.by_kind(on, name, span)? {
            Ok(x) => return Ok(x),
            Err(on) => on,
        };
        let (i, ty) = self.readable(&on.ty, name, span)?;
        if let Some(v) = self.value_of_field(&on.ty, name) {
            self.read_from.insert(span, v);
        }
        let known = self.known_field(&on.ty, name);
        let x = Expr::new(Kind::Field(Box::new(on), i), ty, span).with(known);
        Ok(self.plain_flag(x))
    }

    pub(crate) fn known_field(&self, on: &Ty, name: &str) -> Option<Known> {
        let mut all: Option<Known> = None;
        for st in self.t.members(on) {
            let k = self.t.field_known(st, self.t.field_named(st, name)?)?;
            all = Some(all.map_or_else(|| k.clone(), |a| a.or(k)));
        }
        all
    }

    pub(crate) fn plain_flag(&self, x: Expr) -> Expr {
        let (ty, b) = match &x.ty {
            Ty::Is(b) => (Ty::Bool, *b),
            Ty::Null(t, n) => match **t {
                Ty::Is(b) => (Ty::Bool.or(Some(*n)), b),
                _ => return x,
            },
            _ => return x,
        };
        let known = Known::of(vec![Value::Bool(b)], false);
        self.convert(x, &ty).with(Some(known))
    }

    pub(crate) fn member_of(&mut self, on: Expr, m: &'s StaticMemberExpression<'s>) -> C<Expr> {
        let x = self.member(on, m.property.name.as_str(), m.span)?;
        Ok(match self.path_of_member(m)? {
            Some(p) => self.narrowed(&p, x, true),
            None => x,
        })
    }

    pub(crate) fn path_of_member(
        &mut self,
        m: &'s StaticMemberExpression<'s>,
    ) -> C<Option<super::flow::Path<'s>>> {
        if self.getters.contains(&m.span) {
            return Ok(None);
        }
        Ok(self.path_of(&m.object)?.map(|mut p| {
            p.names.push(m.property.name.as_str());
            p
        }))
    }

    pub(crate) fn readable(&mut self, ot: &Ty, name: &str, span: Span) -> C<(usize, Ty)> {
        if self.has_method(ot, name) {
            return detached(name, span);
        }
        self.private_ok(ot, name, span)?;
        let (i, ty) = self.field(ot, name, span)?;
        if let Ty::Method(_) = ty {
            return detached(name, span);
        }
        Ok((i, ty))
    }

    pub(crate) fn index_get(&mut self, c: &'s ComputedMemberExpression<'s>) -> C<Expr> {
        let mut on = self.expr(&c.object, None)?;
        if c.optional {
            on = self.cut(on, &c.object, "")?;
        }
        if let Some(ty) = self.rigid_at(&on.ty, &c.expression, c.span)? {
            return Ok(Expr::new(Kind::Null, ty, c.span));
        }
        on = self.match_texts(on);
        if matches!(on.ty, Ty::Str | Ty::Lits(_)) {
            return self.character(on, c);
        }
        if self.t.tuple(&on.ty).is_some() {
            let at = self.list_place(&c.expression)?;
            let x = match at.known.as_ref().map(|k| &k.vals[..]) {
                Some([Value::Num(i)]) => self.tuple_at(on, f64::from_bits(*i), c.span)?,
                _ => self.tuple_by_place(on, at, c.span)?,
            };
            return self.maybe_known(c, x);
        }
        if let Some(own) = self.record_here(&on.ty, c.span) {
            let key = self.record_key(&own, &c.expression)?;
            let x = self.record_at(&own, on, key, c.span)?;
            return self.maybe_known(c, x);
        }
        if self.holds_unknown(&on.ty) {
            return self.unknown_key(self.text(c.object.span()), &c.expression, c.span);
        }
        if let Ty::Mix(..) = on.ty.there() {
            return self.one_part_first(&on.ty, c.object.span());
        }
        if self.has_keys(&on.ty) {
            let x = self.keyed_get(on, c)?;
            return self.maybe_known(c, x);
        }
        if let Ty::Null(..) = on.ty {
            return self.maybe_null(&on.ty, c.object.span());
        }
        let el = self.indexed(&on.ty, c.span)?;
        if self.told_from(&on).is_some() {
            let at = self.list_place(&c.expression)?;
            let x = self.told_at(on, at, c.span);
            return self.maybe_known(c, x);
        }
        let el = el.or_null();
        if self.past_the_end(&on) {
            self.assumed_there.insert(c.span);
        }
        let at = self.list_place(&c.expression)?;
        if let Some([Value::Num(i)]) = at.known.as_ref().map(|k| &k.vals[..]) {
            match self.surely_at(on, f64::from_bits(*i), c.span)? {
                Ok(x) => return self.maybe_known(c, x),
                Err(list) => on = list,
            }
        }
        let kind = Kind::Index(Box::new(on), Box::new(at));
        let x = Expr::new(kind, el.ty, c.span).with(el.known);
        self.maybe_known(c, x)
    }

    pub(crate) fn list_place(&mut self, at: &'s Expression<'s>) -> C<Expr> {
        let x = self.place_as(at)?;
        let from = match &x.kind {
            Kind::Fit(from) => &from.ty,
            _ => &x.ty,
        };
        self.asked_for(from, at)?;
        Ok(x)
    }

    fn maybe_known(&mut self, c: &'s ComputedMemberExpression<'s>, x: Expr) -> C<Expr> {
        Ok(match self.path_of_index(c)? {
            Some(p) => self.narrowed(&p, x, true),
            None => x,
        })
    }

    fn character(&mut self, on: Expr, c: &'s ComputedMemberExpression<'s>) -> C<Expr> {
        self.assumed_there.insert(c.span);
        let args = vec![self.convert(on, &Ty::Str), self.list_place(&c.expression)?];
        let kind = Kind::Lib(Lib::Text(StrOp::At), args);
        self.maybe_known(c, Expr::new(kind, Ty::Str.or(Some(Nil::Null)), c.span))
    }

    pub(crate) fn indexed(&self, t: &Ty, span: Span) -> C<Fact> {
        match t {
            Ty::Array(..) => Ok(Fact::element(t)),
            Ty::Null(..) => self.maybe_null(t, span),
            Ty::Str | Ty::Lits(_) => fail(
                span,
                "index-arrays",
                "a string does not change: make a new one, `s.slice(0, i) + c + s.slice(i + 1)`",
            ),
            Ty::Param(_) => self.any_type(t, "has no elements", "unknown[]", span),
            _ => fail(
                span,
                "index-arrays",
                format!("cannot index {}{}", self.name(t), self.by_key(t)),
            ),
        }
    }

    pub(crate) fn new_expr(&mut self, x: &'s NewExpression<'s>, exp: Option<&Ty>) -> C<Expr> {
        if let Some(kind) = self.date_class(&x.callee)? {
            return self.new_date(kind, x);
        }
        if self.is_old_date(&x.callee)? {
            return self.old_date(self.text(x.span), x.span);
        }
        self.js_bytes_made(x)?;
        let Expression::Identifier(id) = &x.callee else {
            return match unparen(&x.callee) {
                Expression::StaticMemberExpression(m) if ident_of(&m.object).is_some() => no_class(
                    self.text(m.span),
                    ident_of(&m.object).unwrap_or_default(),
                    x.span,
                ),
                _ => fail(x.span, "no-new-resource", "`new` needs a class name"),
            };
        };
        let name = id.name.as_str();
        if self.hidden(id)? {
            return fail(
                x.span,
                "no-new-resource",
                format!("`{name}` is a value here, not a class: give one of the two another name"),
            );
        }
        if name == PATTERN && self.free_name(name) {
            return self.made_pattern(&x.arguments, x.span);
        }
        let args = Args::of(&x.arguments);
        if let Some(own) = self.library_type(name) {
            return self.new_collection(shown(own), x, exp);
        }
        let types = x.type_arguments.as_deref();
        let (st, early): (Option<usize>, Early) =
            match self.generic_new(name, types, &args, exp, x.span)? {
                Some((Ty::Struct(st, _), early)) => (Some(st), early),
                _ => (self.class_named(name), vec![]),
            };
        let Some(ci) = st.and_then(|st| self.t.structs[st].cls) else {
            if JS_ERRORS.contains(&name) {
                return fail_fix(
                    id.span,
                    "known-name",
                    format!(
                        "the classes of errors are `Error`, `RangeError`, `TypeError` and `URIError`: write one of them instead of `{name}`, or make a class of your own from one"
                    ),
                    Some((id.span, ERROR.to_owned())),
                );
            }
            if self.is_array(id)? {
                return self.unfilled(x, exp);
            }
            return no_class(name, name, x.span);
        };
        if types.is_some() && !self.gtypes.contains_key(name) {
            return fail(
                x.span,
                "type-argument-count",
                format!("`{name}` has no type parameters: write `new {name}(...)`"),
            );
        }
        let class = std::rc::Rc::clone(&self.t.classes[ci]);
        if class.closed && !self.inside(ci, x.span) {
            return fail(
                x.span,
                "private-stays-inside",
                format!(
                    "the constructor of `{name}` is private: call the static method that makes one"
                ),
            );
        }
        let (called, fills) = (
            format!("`new {name}`"),
            self.fills_of(Target::Func(class.ctor)),
        );
        self.whole_class(&Ty::Struct(class.st, Ro::Mut))?;
        let ps = &class.ctor_params;
        let to = Callee::value(&called, fills.as_ref(), ps).of(Target::Func(class.ctor));
        let out = self.arguments(&to, &args, early, x.span)?.values;
        let ty = Ty::Struct(class.st, Ro::Mut);
        Ok(Expr::new(Kind::Call(class.ctor, out), ty, x.span))
    }

    pub(crate) fn class_named(&self, name: &str) -> Option<usize> {
        match self.aliases.get(name) {
            Some(Alias::Made(Ty::Struct(st, _))) if self.t.structs[*st].cls.is_some() => Some(*st),
            _ => None,
        }
    }
}

pub(crate) fn detached<T>(name: &str, span: Span) -> C<T> {
    fail(
        span,
        "no-detached-method",
        format!(
            "methods cannot be taken as values: call it, `x.{name}(...)`; there are no detached methods or closures"
        ),
    )
}
