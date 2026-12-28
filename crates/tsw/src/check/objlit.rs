use oxc_ast::ast::{
    Expression, ObjectExpression, ObjectMethodKind, ObjectPropertyKind, PropertyKey,
};
use oxc_span::{GetSpan, Span};

use crate::fits::{narrowed, part};
use crate::ir::{Expr, Kind, Moved, Part};
use crate::known::{Known, Value};
use crate::syntax::unparen;
use crate::types::{Fields, Nil, Ro, Shape, Ty};

use super::flow::Fact;
use super::generators::NAME_RULE;
use super::objects::TAG_RULE;
use super::why::unread;
use super::{C, Check, Fail, fail};

const SPREAD_RULE: &str = "object-spread";

pub(crate) type Read = Option<(Span, Expr)>;

#[derive(Clone, Copy)]
pub(crate) struct Prop<'s> {
    pub(crate) name: &'s str,
    pub(crate) value: &'s Expression<'s>,
    pub(crate) span: Span,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Way<'t> {
    Plain,
    Frozen(Option<usize>),
    Asked(&'t Ty),
}

pub(crate) enum Item<'s> {
    Field(Prop<'s>),
    Spread(Copied),
}

pub(crate) struct Copied {
    x: Expr,
    st: usize,
    ro: Ro,
    maybe: bool,
}

pub(crate) fn key_name<'s>(k: &PropertyKey<'s>) -> Option<&'s str> {
    match k {
        PropertyKey::StaticIdentifier(k) => Some(k.name.as_str()),
        PropertyKey::StaticStringLiteral(s) | PropertyKey::StringLiteral(s) => s.value.as_str(),
        _ => None,
    }
}

fn worked_out(p: &ObjectPropertyKind<'_>) -> bool {
    matches!(p, ObjectPropertyKind::ObjectProperty(p) if p.key.is_computed())
}

pub(crate) fn lasting(x: &Expr) -> Option<Known> {
    let number = match &x.ty {
        Ty::Null(t, _) => t.num().is_some(),
        t => t.num().is_some(),
    };
    let known = x.known.as_ref().filter(|k| !k.fresh && !k.is_empty());
    known.filter(|k| number || k.has_form()).map(Known::kept)
}

fn copy_part(c: Copied, st: usize, takes: Vec<Moved>) -> Part {
    if c.st == st && !c.maybe && takes.iter().all(|m| !m.if_there) {
        return Part::All(c.x);
    }
    Part::Some(c.x, takes)
}

impl<'s> Check<'s> {
    fn items(
        &mut self,
        o: &'s ObjectExpression<'s>,
        given: &'s [ObjectPropertyKind<'s>],
        want: Option<&Ty>,
    ) -> C<Vec<Item<'s>>> {
        let mut out: Vec<Item<'s>> = vec![];
        for p in given {
            let p = match p {
                ObjectPropertyKind::SpreadProperty(s) => {
                    let one = self.copied(&s.argument, want)?;
                    self.not_overwritten(&out, &one)?;
                    out.push(Item::Spread(one));
                    continue;
                }
                ObjectPropertyKind::ObjectProperty(p) => p,
                ObjectPropertyKind::MethodProperty(p) if p.kind == ObjectMethodKind::Method => {
                    return fail(
                        p.span,
                        NAME_RULE,
                        "a generator is a function or a method of a class: write it as `function* items() { ... }` and give it here, `items: () => items()`",
                    );
                }
                p => {
                    return fail(
                        p.span(),
                        "known-syntax",
                        "an object literal holds values, `name: value`: a getter or a setter goes in a class",
                    );
                }
            };
            let name = key_name(&p.key).filter(|_| !p.key.is_computed());
            let Some(name) = name else {
                self.not_number_keys(o)?;
                return fail(
                    p.span,
                    "known-syntax",
                    "a key worked out while the program runs is for a `Record`: give this object the type `Record<string, V>`",
                );
            };
            let twice = |i: &Item<'s>| matches!(i, Item::Field(f) if f.name == name);
            if out.iter().any(twice) {
                return fail(p.span, "one-definition", format!("`{name}` given twice"));
            }
            out.push(Item::Field(Prop {
                name,
                value: &p.value,
                span: p.span,
            }));
        }
        Ok(out)
    }

    fn copied(&mut self, e: &'s Expression<'s>, want: Option<&Ty>) -> C<Copied> {
        let x = self.spread_value(e, want)?;
        let x = self.apparent(x);
        let maybe = matches!(x.ty, Ty::Null(..));
        match *x.ty.there() {
            Ty::Struct(..) if self.t.error_class(&x.ty).is_some() => fail(
                e.span(),
                SPREAD_RULE,
                "a spread does not copy an error's `message` and `name`: write the fields you need, `{ message: e.message }`",
            ),
            Ty::Struct(st, ro)
                if self.t.structs[st].shape == Shape::Object
                    && (self.t.structs[st].own.is_none() || self.in_library(e.span())) =>
            {
                self.no_methods_left(st, e.span())?;
                Ok(Copied { x, st, ro, maybe })
            }
            ref t if self.holds_unknown(t) => self.unknown_spread(e.span()),
            Ty::Param(_) => self.any_type(&x.ty, "has no fields", "{ id: string }", e.span()),
            Ty::Union(u, _) | Ty::Cases(u, ..) => fail(
                e.span(),
                "check-kind-first",
                format!(
                    "a spread copies one member of {}: {} first",
                    self.name(&x.ty),
                    self.t.how_to_tell(u)
                ),
            ),
            _ if self.dated(&x.ty).is_some() => fail(
                e.span(),
                SPREAD_RULE,
                format!(
                    "a spread does not copy {}: change parts of it with `x.with({{ ... }})`",
                    self.name(&x.ty)
                ),
            ),
            _ => fail(
                e.span(),
                SPREAD_RULE,
                format!("a spread copies an object, not {}", self.name(&x.ty)),
            ),
        }
    }

    pub(crate) fn no_methods_left(&self, st: usize, span: Span) -> C<()> {
        let mut all = self.t.fields(st).iter();
        match all.find(|(_, t)| matches!(t, Ty::Method(_))) {
            Some((name, _)) => fail(
                span,
                SPREAD_RULE,
                format!(
                    "`...` does not copy a method, and {} has `{name}`: write the fields you need",
                    self.t.structs[st].name
                ),
            ),
            None => Ok(()),
        }
    }

    fn not_overwritten(&self, before: &[Item<'s>], one: &Copied) -> C<()> {
        for i in before {
            if let Item::Field(f) = i
                && self.surely(one, f.name)
            {
                return fail(
                    f.span,
                    SPREAD_RULE,
                    format!(
                        "the spread after it has `{0}` too, so this `{0}` is never used: write it after the spread",
                        f.name
                    ),
                );
            }
        }
        Ok(())
    }

    pub(crate) fn object(&mut self, o: &'s ObjectExpression<'s>, exp: Option<&Ty>) -> C<Expr> {
        let want = match exp {
            Some(Ty::Null(t, _)) => Some(&**t),
            t => t,
        };
        let record = match want {
            Some(t) if self.record_here(t, o.span).is_some() => Some(t.clone()),
            Some(Ty::Struct(..) | Ty::Union(..) | Ty::Cases(..)) => None,
            _ => self.spread_record(o)?,
        };
        if let Some(t) = record {
            return self.record_literal(o, &t);
        }
        if let Some(x) = self.rigid_object(o, want)? {
            return Ok(x);
        }
        let given = o.properties.iter().rposition(|p| !worked_out(p));
        let (given, keyed) = o.properties.split_at(given.map_or(0, |last| last + 1));
        if !given.is_empty() && !keyed.is_empty() {
            let made = self.object_from(o, given, want)?;
            return self.keyed_literal(made, keyed, o.span);
        }
        self.object_from(o, &o.properties, want)
    }

    fn object_from(
        &mut self,
        o: &'s ObjectExpression<'s>,
        given: &'s [ObjectPropertyKind<'s>],
        want: Option<&Ty>,
    ) -> C<Expr> {
        let items = self.items(o, given, want)?;
        let mut tag = None;
        let known = match want {
            Some(Ty::Struct(i, _)) => Some(*i),
            Some(Ty::Union(u, _) | Ty::Cases(u, ..)) => {
                let (st, x) = self.picked(*u, &items, o.span)?;
                tag = x;
                Some(st)
            }
            _ => None,
        };
        let Some(st) = known else {
            return self.untyped_object(items, Way::Plain, o.span);
        };
        if self.t.structs[st].cls.is_some() {
            let n = &self.t.structs[st].name;
            return fail(
                o.span,
                "new-for-classes",
                format!("{n} is a class: make it with `new {n}(...)`, not an object literal"),
            );
        }
        if self.t.structs[st].shape == Shape::Tuple {
            return fail(
                o.span,
                "tuple-values",
                format!(
                    "{} is a tuple: write its values in order, `[a, b]`",
                    self.t.structs[st].name
                ),
            );
        }
        if let Some(t) = want
            && self.t.own(t).is_some()
            && !self.in_library(o.span)
        {
            return self.no_own_literal(t, o.span);
        }
        self.something_in_common(st, &items, o.span)?;
        let ro = match want {
            Some(t) if t.readonly() => Ro::Deep,
            _ => Ro::Mut,
        };
        self.object_of_type((st, ro), items, tag, o.span)
    }

    fn something_in_common(&self, st: usize, items: &[Item<'s>], span: Span) -> C<()> {
        let fields = self.t.fields(st);
        let given = self.names_of(items);
        let needed = (0..fields.len()).any(|i| !self.t.left_out(st, i));
        let shared = fields.iter().any(|(n, _)| given.contains(n));
        let written = items.iter().any(|i| matches!(i, Item::Field(_)));
        if needed || shared || written || fields.is_empty() || given.is_empty() {
            return Ok(());
        }
        fail(
            span,
            SPREAD_RULE,
            format!(
                "nothing copied here is a field of {}, which has `{}`: write the fields it takes",
                self.t.structs[st].name, fields[0].0
            ),
        )
    }

    pub(crate) fn frozen_object(
        &mut self,
        o: &'s ObjectExpression<'s>,
        exp: Option<&Ty>,
    ) -> C<Expr> {
        if let Some(want) = exp.filter(|t| self.numbered(t)) {
            return self.record_literal(o, &want.there().deep());
        }
        let items = self.items(o, &o.properties, None)?;
        let like = match exp {
            Some(Ty::Struct(st, _)) => Some(*st),
            _ => None,
        };
        let mut x = self.untyped_object(items, Way::Frozen(like), o.span)?;
        x.ty = self.as_const_type(&x.ty);
        Ok(x)
    }

    fn picked(&mut self, u: usize, items: &[Item<'s>], span: Span) -> C<(usize, Read)> {
        let mut read = None;
        let tag = self.t.unions[u].tag.clone();
        if !self.t.unions[u].told.is_empty() {
            return self.told_member(u, items, span).map(|st| (st, None));
        }
        if tag.is_empty() {
            return self.only_plain(u, span).map(|st| (st, None));
        }
        let values = match items.iter().rfind(|i| self.gives(i, &tag)) {
            Some(Item::Field(f)) => {
                let (values, x) = self.tag_values(f.value)?;
                read = x;
                values
            }
            Some(Item::Spread(c)) => {
                let ty = self.t.type_of_field(c.st, &tag).cloned();
                self.told_values(ty.and_then(|t| self.values(&Fact::bare(t))))
            }
            None => vec![],
        };
        let count = self.t.unions[u].variants.len();
        let held = |v: &Value| (0..count).find(|c| self.t.kind_of(u, *c).as_ref() == Some(v));
        if let Some(value) = values.iter().find(|v| held(v).is_none()) {
            return fail(
                span,
                "known-kind",
                format!(
                    "{} has no member with `{tag}: {}`",
                    self.t.unions[u].name,
                    value.shown()
                ),
            );
        }
        let cases: Vec<usize> = values.iter().filter_map(held).collect();
        if let Ty::Struct(st, _) = self.t.of_cases(u, &cases, Ro::Mut) {
            return Ok((st, read));
        }
        let kinds: Vec<String> = (0..count).map(|v| self.t.kind_shown(u, v)).collect();
        fail(
            span,
            TAG_RULE,
            format!(
                "{} is told apart by `{tag}`: write it here with one of its values, {}",
                self.t.unions[u].name,
                kinds.join(", ")
            ),
        )
    }

    fn told_member(&self, u: usize, items: &[Item<'s>], span: Span) -> C<usize> {
        let def = &self.t.unions[u];
        let mut given = vec![];
        for name in &def.told {
            if !items.iter().any(|i| self.gives(i, name)) {
                continue;
            }
            if !self.givers(items, name).1 {
                return fail(
                    span,
                    TAG_RULE,
                    format!(
                        "{} is told apart by its fields, and `{name}` may be missing here: write one object for each member",
                        def.name
                    ),
                );
            }
            given.push(name.as_str());
        }
        let told = |st: &&usize| self.t.told_fields(**st, &def.told);
        if let Some(st) = def.variants.iter().find(|st| told(st) == given) {
            return Ok(*st);
        }
        let mut near = def.variants.iter().filter(|st| {
            let own = told(st);
            given.iter().all(|n| own.contains(n))
        });
        match (near.next(), near.next()) {
            (Some(st), None) => return Ok(*st),
            (Some(_), Some(_)) => {}
            (None, _) => {
                let given: Vec<String> = given.iter().map(|n| format!("`{n}`")).collect();
                return fail(
                    span,
                    TAG_RULE,
                    format!(
                        "no one member of {} has {}: an object is one of its members",
                        def.name,
                        given.join(" and ")
                    ),
                );
            }
        }
        let all = def.variants.iter().map(|st| &self.t.structs[*st].name[..]);
        fail(
            span,
            TAG_RULE,
            format!(
                "{} is told apart by its fields: write all of one member, {}",
                def.name,
                all.collect::<Vec<_>>().join(" or ")
            ),
        )
    }

    fn only_plain(&self, u: usize, span: Span) -> C<usize> {
        let def = &self.t.unions[u];
        let plain = |i: &&usize| self.t.made_name(**i).is_none();
        match def.variants.iter().find(plain) {
            Some(st) => Ok(*st),
            None => fail(
                span,
                "new-for-classes",
                format!(
                    "each member of {} is made with `new`, not with an object literal",
                    def.name
                ),
            ),
        }
    }

    fn told_values(&self, known: Option<Known>) -> Vec<Value> {
        known.map_or_else(Vec::new, |k| k.vals.to_vec())
    }

    fn tag_values(&mut self, e: &'s Expression<'s>) -> C<(Vec<Value>, Read)> {
        match unparen(e) {
            Expression::StringLiteral(s) => {
                let value = s.value.as_str().map(|s| Value::Str(s.into()));
                return Ok((value.into_iter().collect(), None));
            }
            Expression::BooleanLiteral(b) => return Ok((vec![Value::Bool(b.value)], None)),
            _ => {}
        }
        let x = self.expr(e, None)?;
        let values = self.told_values(self.values(&self.own(&x)));
        Ok((values, Some((e.span(), x))))
    }

    pub(crate) fn object_of_type(
        &mut self,
        (st, ro): (usize, Ro),
        items: Vec<Item<'s>>,
        mut tag: Read,
        span: Span,
    ) -> C<Expr> {
        let mut values = vec![];
        for item in &items {
            values.push(match item {
                Item::Field(f) => {
                    let Some(p) = self.t.field_named(st, f.name) else {
                        return self.no_such_field(st, f);
                    };
                    if self.t.left_out(st, p) {
                        self.not_undefined(f)?;
                    }
                    let want = match &self.t.field(st, p).1 {
                        Ty::Method(k) => Ty::Fn(*k),
                        t => part(t, ro),
                    };
                    Some(match tag.take_if(|(at, _)| *at == f.value.span()) {
                        Some((at, x)) => self.fit(x, &want, at)?,
                        None if *want.there() == Ty::I64 && self.counts_in.contains(&span) => {
                            self.count_as(f.value, &want)?
                        }
                        None => {
                            let known = self.t.field_known(st, p).cloned();
                            self.elem_as(f.value, &Fact { ty: want, known })?
                        }
                    })
                }
                Item::Spread(c) => {
                    self.all_read(c, st, span)?;
                    None
                }
            });
        }
        self.assembled(st, items, values, span)
    }

    pub(crate) fn shown_object(&mut self, o: &'s ObjectExpression<'s>, want: &Ty) -> C<Expr> {
        if self.numbered(want) {
            return self.record_literal(o, want.there());
        }
        let items = self.items(o, &o.properties, Some(want))?;
        let picked;
        let want = match want.there() {
            Ty::Union(u, ro) | Ty::Cases(u, _, ro) => {
                let (st, _) = self.picked(*u, &items, o.span)?;
                picked = Ty::Struct(st, *ro);
                &picked
            }
            t => t,
        };
        self.untyped_object(items, Way::Asked(want), o.span)
    }

    fn asked_field(&self, want: &Ty, f: &Prop<'s>) -> C<Ty> {
        if let Some(own) = self.record_here(want, f.span) {
            return self.entry_asked(&own, f.name, f.span);
        }
        let Ty::Struct(st, _) = want else {
            unreachable!("an object is asked for")
        };
        match self.t.type_of_field(*st, f.name) {
            Some(t) => Ok(t.clone()),
            None => self.no_such_field(*st, f),
        }
    }

    fn all_read(&self, c: &Copied, st: usize, span: Span) -> C<()> {
        match self.t.unread(c.st, st) {
            Some(name) => fail(
                span,
                SPREAD_RULE,
                format!("the spread has a field too many: {}", unread(name)),
            ),
            None => Ok(()),
        }
    }

    fn no_such_field<T>(&self, st: usize, f: &Prop<'s>) -> C<T> {
        fail(
            f.span,
            "known-field",
            format!("{} has no field `{}`", self.t.structs[st].name, f.name),
        )
    }

    fn assembled(
        &self,
        st: usize,
        items: Vec<Item<'s>>,
        values: Vec<Option<Expr>>,
        span: Span,
    ) -> C<Expr> {
        let fields = self.t.fields(st);
        let mut given = vec![];
        let mut parts = vec![];
        for (p, (n, ty)) in fields.iter().enumerate() {
            let (from, sure) = self.givers(&items, n);
            if !sure && !self.t.left_out(st, p) {
                let spread = from.iter().find_map(|k| match &items[*k] {
                    Item::Spread(c) if c.maybe => self.say_there(c.x.span).map(|_| &c.x),
                    _ => None,
                });
                if let Some(x) = spread {
                    return self.maybe_null(&x.ty, x.span);
                }
                return self.no_value(n, !from.is_empty(), span);
            }
            if from.is_empty() {
                parts.push(Part::Field(p, Expr::new(Kind::Null, ty.clone(), span)));
            }
            given.push(from);
        }
        let mut shared = false;
        for (k, (item, value)) in items.into_iter().zip(values).enumerate() {
            parts.push(match (item, value) {
                (Item::Field(f), Some(x)) => {
                    let p = self.t.field_named(st, f.name).expect("its type was read");
                    let own = &fields[p].1;
                    let whole = self.t.assignable(&x.ty, &own.clone().opened().0);
                    shared |= !whole;
                    Part::Field(
                        p,
                        self.convert(x, &if whole { own.clone() } else { own.deep() }),
                    )
                }
                (Item::Spread(c), _) => {
                    let takes = self.moved(&c, k, fields, &given);
                    for m in &takes {
                        shared |= self.shares(&c, st, &fields[m.to], m.if_there)?;
                    }
                    copy_part(c, st, takes)
                }
                (Item::Field(_), None) => unreachable!("each field has a value"),
            });
        }
        let ro = if shared { Ro::Parts } else { Ro::Mut };
        Ok(Expr::new(Kind::Object(parts), Ty::Struct(st, ro), span))
    }

    fn moved(
        &self,
        c: &Copied,
        k: usize,
        fields: &[(String, Ty)],
        given: &[Vec<usize>],
    ) -> Vec<Moved> {
        let mut out = vec![];
        for (to, from) in given.iter().enumerate() {
            let Some(at) = from.iter().position(|i| *i == k) else {
                continue;
            };
            let own = self.t.field_named(c.st, &fields[to].0);
            let from = own.expect("the spread has it");
            out.push(Moved {
                from,
                to,
                set_before: at > 0,
                if_there: at > 0 && self.t.left_out(c.st, from),
            });
        }
        out
    }

    fn no_value<T>(&self, n: &str, may: bool, span: Span) -> C<T> {
        let why = if may {
            format!("the spread may leave `{n}` out: give it a value before the spread")
        } else {
            format!("missing field `{n}`")
        };
        fail(span, "every-field", why)
    }

    fn surely(&self, c: &Copied, name: &str) -> bool {
        let p = self.t.public_field(c.st, name);
        !c.maybe && p.is_some_and(|p| !self.t.left_out(c.st, p))
    }

    fn givers(&self, items: &[Item<'s>], name: &str) -> (Vec<usize>, bool) {
        let mut out = vec![];
        for (k, i) in items.iter().enumerate().rev() {
            if !self.gives(i, name) {
                continue;
            }
            out.push(k);
            if !matches!(i, Item::Spread(c) if !self.surely(c, name)) {
                out.reverse();
                return (out, true);
            }
        }
        out.reverse();
        (out, false)
    }

    fn gives(&self, i: &Item<'s>, name: &str) -> bool {
        match i {
            Item::Field(f) => f.name == name,
            Item::Spread(c) => self.t.public_field(c.st, name).is_some(),
        }
    }

    fn shares(
        &self,
        c: &Copied,
        st: usize,
        (name, want): &(String, Ty),
        if_there: bool,
    ) -> C<bool> {
        let own = self.given_type(c, name);
        let own = if if_there { own.there().clone() } else { own };
        let held = |st| {
            let p = self.t.field_named(st, name)?;
            self.t.field_known(st, p)
        };
        if let Some(k) = held(st)
            && !held(c.st).is_some_and(|own| own.within(k))
        {
            return self.outside(k, want, c.x.span);
        }
        let own = narrowed(&own, held(c.st), want);
        if self.t.assignable(&own, want) {
            return Ok(false);
        }
        if c.ro != Ro::Mut && self.t.assignable(&own, &want.deep()) {
            return Ok(true);
        }
        fail(
            c.x.span,
            SPREAD_RULE,
            format!(
                "the spread gives `{name}` as {}, and here it is {}",
                self.name(&own),
                self.name(want)
            ),
        )
    }

    fn given_type(&self, c: &Copied, name: &str) -> Ty {
        let p = self.t.field_named(c.st, name).expect("the spread has it");
        let ty = &self.t.field(c.st, p).1;
        part(ty, c.ro)
    }

    fn untyped_object(&mut self, items: Vec<Item<'s>>, way: Way<'_>, span: Span) -> C<Expr> {
        let names = self.names_of(&items);
        let base = items.iter().find_map(|i| match i {
            Item::Spread(c) if way == Way::Plain && self.t.structs[c.st].cls.is_none() => {
                (self.t.fields(c.st).len() == names.len()).then_some(c.st)
            }
            _ => None,
        });
        let mut values = vec![];
        for item in &items {
            values.push(match item {
                Item::Field(f) => {
                    let of = |st: usize| self.t.type_of_field(st, f.name).cloned();
                    Some(match way {
                        Way::Plain => self.field_value(f, base.and_then(of).as_ref())?,
                        Way::Frozen(st) => self.frozen_part(f.value, st.and_then(of).as_ref())?,
                        Way::Asked(want) => {
                            let want = self.asked_field(want, f)?;
                            self.shown_part(f.value, &want)?
                        }
                    })
                }
                Item::Spread(_) => None,
            });
        }
        let mut out = Fields::default();
        let mut keeps = base.is_some();
        for n in names {
            let (from, sure) = self.givers(&items, &n);
            let Fact { ty, known } = self.united(&items, &values, &from, &n)?;
            if let Some(b) = base {
                let p = self.t.field_named(b, &n).expect("the base has every name");
                let own = &self.t.field(b, p).1;
                let spread = matches!(items[from[0]], Item::Spread(_));
                keeps &= ty == *own || spread && ty == own.deep();
                keeps &= self.t.field_known(b, p) == known.as_ref();
                keeps &= self.t.left_out(b, p) != sure;
            }
            out.push(n, ty, false, !sure);
            out.known.push(known);
        }
        let st = match base.filter(|_| keeps) {
            Some(b) => b,
            None => self.inline_struct(out),
        };
        self.assembled(st, items, values, span)
    }

    fn united(
        &self,
        items: &[Item<'s>],
        values: &[Option<Expr>],
        from: &[usize],
        name: &str,
    ) -> C<Fact> {
        let mut all: Option<Fact> = None;
        for k in from {
            let own = match (&items[*k], &values[*k]) {
                (Item::Spread(c), _) => {
                    let p = self.t.field_named(c.st, name).expect("the spread has it");
                    let known = self.t.field_known(c.st, p).cloned();
                    let ty = self.given_type(c, name);
                    let ty = match (&all, self.t.left_out(c.st, p)) {
                        (Some(_), true) => ty.there().clone(),
                        (None, false) if c.maybe => ty.or(Some(Nil::Missing)),
                        _ => ty,
                    };
                    Fact { ty, known }
                }
                (Item::Field(_), x) => {
                    let x = x.as_ref().expect("a field has a value");
                    let known = lasting(x);
                    let ty = x.ty.clone();
                    Fact { ty, known }
                }
            };
            let Some(was) = all else {
                all = Some(own);
                continue;
            };
            let more = &own.ty;
            let Some(ty) = self.both_types(&was.ty, more) else {
                let Item::Spread(c) = &items[*k] else {
                    unreachable!("a value written for a field always gives it")
                };
                return fail(
                    c.x.span,
                    SPREAD_RULE,
                    format!(
                        "the spread gives `{name}` as {}, and it is {} before it",
                        self.name(more),
                        self.name(&was.ty)
                    ),
                );
            };
            let known = match (&was.known, &own.known) {
                (Some(a), Some(b)) => Some(a.or(b)),
                _ => None,
            };
            all = Some(Fact { ty, known });
        }
        Ok(all.expect("the names come from the items"))
    }

    pub(crate) fn given_parts(&self, x: &Expr) -> Vec<(String, Fact)> {
        let (Kind::Object(parts), Ty::Struct(st, _)) = (&x.kind, &x.ty) else {
            return vec![];
        };
        let fields = self.t.fields(*st);
        let copied = |i: usize| {
            parts
                .iter()
                .any(|p| matches!(p, Part::Some(_, all) if all.iter().any(|m| m.to == i)))
        };
        let given = parts.iter().filter_map(|p| match p {
            Part::Field(p, x) if !copied(*p) => {
                let (name, ty) = &fields[*p];
                Some((name.clone(), self.assigned(ty, x)?))
            }
            _ => None,
        });
        given.collect()
    }

    fn names_of(&self, items: &[Item<'s>]) -> Vec<String> {
        let mut names: Vec<String> = vec![];
        for i in items {
            let own: Vec<&str> = match i {
                Item::Field(f) => vec![f.name],
                Item::Spread(c) => {
                    let all = self.t.fields(c.st).iter().map(|(n, _)| n.as_str());
                    all.filter(|n| self.gives(i, n)).collect()
                }
            };
            for n in own {
                if !names.iter().any(|m| m == n) {
                    names.push(n.to_owned());
                }
            }
        }
        names
    }

    fn field_value(&mut self, f: &Prop<'s>, like: Option<&Ty>) -> C<Expr> {
        let hint = like.filter(|t| !self.t.holds_literals(t));
        let as_before = hint.and_then(|t| {
            self.tried(|s| {
                let x = s.expr(f.value, hint)?;
                let goes = s.t.assignable(&x.ty, t);
                goes.then(|| s.convert(x, t)).ok_or(Fail::Told)
            })
        });
        if let Some(x) = as_before {
            return Ok(x);
        }
        let x = self.expr(f.value, None)?;
        let x = self.own_type(x)?;
        Ok(match like {
            Some(t) if self.t.assignable(&x.ty, t) => self.convert(x, t),
            _ => x,
        })
    }

    pub(crate) fn own_type(&mut self, x: Expr) -> C<Expr> {
        match &x.ty {
            Ty::NullLit => {
                return fail(
                    x.span,
                    "null-with-a-type",
                    "`null` needs a type: write the type of the object, `const o: T = { ... }`",
                );
            }
            _ if self.holds_nothing(&x.ty) => {
                return fail(x.span, "void-is-not-a-value", "void value");
            }
            _ => {}
        }
        let own = x.known.as_ref().filter(|k| !k.fresh && !k.is_empty());
        let own = own.filter(|k| x.ty.there().num().is_none() && !k.has_form());
        let own = own.cloned();
        let ty = match self.known_type(&x.ty, own.as_ref()) {
            t if t == x.ty => t.value(),
            t => t,
        };
        let x = self.as_lits(x, Some(&ty));
        Ok(self.convert(x, &ty))
    }
}
