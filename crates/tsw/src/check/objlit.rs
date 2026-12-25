use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind, PropertyKey};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind, Part};
use crate::known::{Known, Value};
use crate::syntax::unparen;
use crate::types::{Ro, Ty};

use super::flow::Fact;
use super::objects::TAG_RULE;
use super::{C, Check, fail};

const SPREAD_RULE: &str = "object-spread";

type Read = Option<(Span, Expr)>;

#[derive(Clone, Copy)]
struct Prop<'s> {
    name: &'s str,
    value: &'s Expression<'s>,
    span: Span,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    Plain,
    Frozen(Option<usize>),
}

enum Item<'s> {
    Field(Prop<'s>),
    Spread(Copied),
}

struct Copied {
    x: Expr,
    st: usize,
    ro: Ro,
}

pub(crate) fn key_name<'s>(k: &PropertyKey<'s>) -> Option<&'s str> {
    match k {
        PropertyKey::StaticIdentifier(k) => Some(k.name.as_str()),
        PropertyKey::StringLiteral(s) => s.value.as_str(),
        _ => None,
    }
}

pub(crate) fn lasting(x: &Expr) -> Option<Known> {
    let number = match &x.ty {
        Ty::Null(t) => t.num().is_some(),
        t => t.num().is_some(),
    };
    let known = x.known.as_ref().filter(|k| !k.fresh && !k.is_empty());
    known.filter(|_| number).map(Known::kept)
}

impl<'s> Check<'s> {
    fn items(&mut self, o: &'s ObjectExpression<'s>) -> C<Vec<Item<'s>>> {
        let mut out: Vec<Item<'s>> = vec![];
        for p in &o.properties {
            let p = match p {
                ObjectPropertyKind::SpreadProperty(s) => {
                    let one = self.copied(&s.argument)?;
                    self.not_overwritten(&out, &one)?;
                    out.push(Item::Spread(one));
                    continue;
                }
                ObjectPropertyKind::ObjectProperty(p) => p,
                p => return fail(p.span(), "known-syntax", "only `name: value` properties"),
            };
            let name = key_name(&p.key).filter(|_| !p.key.is_computed());
            let Some(name) = name else {
                return fail(p.span, "known-syntax", "only `name: value` properties");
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

    fn copied(&mut self, e: &'s Expression<'s>) -> C<Copied> {
        let x = self.expr(e, None)?;
        match x.ty {
            Ty::Struct(st, ro) => Ok(Copied { x, st, ro }),
            Ty::Null(_) => self.maybe_null(&x.ty, e.span()),
            Ty::Union(u, _) | Ty::Cases(u, ..) => {
                let tag = &self.t.unions[u].tag;
                fail(
                    e.span(),
                    "check-kind-first",
                    format!(
                        "a spread copies one member of {}: test `.{tag}` first",
                        self.name(&x.ty)
                    ),
                )
            }
            _ => fail(
                e.span(),
                SPREAD_RULE,
                format!("a spread copies an object, not {}", self.name(&x.ty)),
            ),
        }
    }

    fn not_overwritten(&self, before: &[Item<'s>], one: &Copied) -> C<()> {
        for i in before {
            if let Item::Field(f) = i
                && self.t.public_field(one.st, f.name).is_some()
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
        let items = self.items(o)?;
        let want = match exp {
            Some(Ty::Null(t)) => Some(&**t),
            t => t,
        };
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
        self.object_of_type(st, items, tag, o.span)
    }

    pub(crate) fn frozen_object(
        &mut self,
        o: &'s ObjectExpression<'s>,
        exp: Option<&Ty>,
    ) -> C<Expr> {
        let items = self.items(o)?;
        let like = match exp {
            Some(Ty::Struct(st, _)) => Some(*st),
            _ => None,
        };
        let mut x = self.untyped_object(items, Way::Frozen(like), o.span)?;
        x.ty = x.ty.deep();
        Ok(x)
    }

    fn picked(&mut self, u: usize, items: &[Item<'s>], span: Span) -> C<(usize, Read)> {
        let mut read = None;
        let tag = self.t.unions[u].tag.clone();
        let value = match items.iter().rfind(|i| self.gives(i, &tag)) {
            Some(Item::Field(f)) => {
                let (value, x) = self.tag_value(f.value)?;
                read = x;
                value
            }
            Some(Item::Spread(c)) => {
                let p = self.t.field_named(c.st, &tag);
                p.and_then(|p| self.t.only_value(&self.t.fields(c.st)[p].1))
            }
            None => None,
        };
        let count = self.t.unions[u].variants.len();
        let Some(value) = value else {
            let kinds: Vec<String> = (0..count).map(|v| self.t.kind_shown(u, v)).collect();
            return fail(
                span,
                TAG_RULE,
                format!(
                    "{} is told apart by `{tag}`: write it here with one of its values, {}",
                    self.t.unions[u].name,
                    kinds.join(", ")
                ),
            );
        };
        let found = (0..count).find(|v| self.t.kind_of(u, *v).as_ref() == Some(&value));
        match found {
            Some(v) => Ok((self.t.unions[u].variants[v], read)),
            None => fail(
                span,
                "known-kind",
                format!(
                    "{} has no member with `{tag}: {}`",
                    self.t.unions[u].name,
                    value.shown()
                ),
            ),
        }
    }

    fn tag_value(&mut self, e: &'s Expression<'s>) -> C<(Option<Value>, Read)> {
        match unparen(e) {
            Expression::StringLiteral(s) => {
                return Ok((s.value.as_str().map(|s| Value::Str(s.into())), None));
            }
            Expression::BooleanLiteral(b) => return Ok((Some(Value::Bool(b.value)), None)),
            _ => {}
        }
        let x = self.expr(e, None)?;
        let known = self.values(&self.own(&x));
        let one = known.and_then(|k| match &k.vals[..] {
            [one] => Some(one.clone()),
            _ => None,
        });
        Ok((one, Some((e.span(), x))))
    }

    fn object_of_type(
        &mut self,
        st: usize,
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
                    let want = self.t.fields(st)[p].1.clone();
                    Some(match tag.take_if(|(at, _)| *at == f.value.span()) {
                        Some((at, x)) => self.fit(x, &want, at)?,
                        None => {
                            let known = self.t.field_known(st, p).cloned();
                            self.elem_as(f.value, &Fact { ty: want, known })?
                        }
                    })
                }
                Item::Spread(_) => None,
            });
        }
        self.assembled(st, items, values, span)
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
        let mut given: Vec<Option<usize>> = vec![None; fields.len()];
        for (p, (n, _)) in fields.iter().enumerate() {
            given[p] = items.iter().rposition(|i| self.gives(i, n));
            if given[p].is_none() {
                return fail(span, "every-field", format!("missing field `{n}`"));
            }
        }
        let mut shared = false;
        let mut parts = vec![];
        for (k, (item, value)) in items.into_iter().zip(values).enumerate() {
            parts.push(match (item, value) {
                (Item::Field(f), Some(x)) => {
                    let p = self.t.field_named(st, f.name).expect("its type was read");
                    Part::Field(p, x)
                }
                (Item::Spread(c), _) => {
                    let takes = |p: &usize| given[*p] == Some(k);
                    let takes: Vec<usize> = (0..fields.len()).filter(takes).collect();
                    for p in &takes {
                        shared |= self.shares(&c, st, &fields[*p])?;
                    }
                    self.copy_part(c, st, &takes)
                }
                (Item::Field(_), None) => unreachable!("each field has a value"),
            });
        }
        let ro = if shared { Ro::Parts } else { Ro::Mut };
        Ok(Expr::new(Kind::Object(parts), Ty::Struct(st, ro), span))
    }

    fn gives(&self, i: &Item<'s>, name: &str) -> bool {
        match i {
            Item::Field(f) => f.name == name,
            Item::Spread(c) => self.t.public_field(c.st, name).is_some(),
        }
    }

    fn shares(&self, c: &Copied, st: usize, (name, want): &(String, Ty)) -> C<bool> {
        let own = self.given_type(c, name);
        let held = |st| {
            let p = self.t.field_named(st, name)?;
            self.t.field_known(st, p)
        };
        if let Some(k) = held(st)
            && !held(c.st).is_some_and(|own| own.within(k))
        {
            return self.outside(k, want, c.x.span);
        }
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
        let ty = &self.t.fields(c.st)[p].1;
        if c.ro == Ro::Mut {
            ty.clone()
        } else {
            ty.deep()
        }
    }

    fn copy_part(&self, c: Copied, st: usize, takes: &[usize]) -> Part {
        if c.st == st {
            return Part::All(c.x);
        }
        let to = self.t.fields(st);
        let from = |p: usize| self.t.field_named(c.st, &to[p].0).expect("it gives it");
        let pairs = takes.iter().map(|p| (from(*p), *p)).collect();
        Part::Some(c.x, pairs)
    }

    fn untyped_object(&mut self, items: Vec<Item<'s>>, way: Way, span: Span) -> C<Expr> {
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
                    let st = match way {
                        Way::Plain => base,
                        Way::Frozen(st) => st,
                    };
                    let like = st.and_then(|st| self.t.type_of_field(st, f.name)).cloned();
                    Some(match way {
                        Way::Plain => self.field_value(f, like.as_ref())?,
                        Way::Frozen(_) => self.frozen_part(f.value, like.as_ref())?,
                    })
                }
                Item::Spread(_) => None,
            });
        }
        let mut fields = vec![];
        let mut known = vec![];
        let mut keeps = base.is_some();
        for n in names {
            let k = items.iter().rposition(|i| self.gives(i, &n));
            let k = k.expect("the names come from the items");
            let (ty, held) = match (&items[k], &values[k]) {
                (Item::Spread(c), _) => {
                    let p = self.t.field_named(c.st, &n).expect("the spread has it");
                    (self.given_type(c, &n), self.t.field_known(c.st, p).cloned())
                }
                (Item::Field(_), x) => {
                    let x = x.as_ref().expect("a field has a value");
                    (x.ty.clone(), lasting(x))
                }
            };
            if let Some(b) = base {
                let p = self.t.field_named(b, &n).expect("the base has every name");
                let own = &self.t.fields(b)[p].1;
                keeps &= ty == *own || matches!(items[k], Item::Spread(_)) && ty == own.deep();
                keeps &= self.t.field_known(b, p) == held.as_ref();
            }
            fields.push((n, ty));
            known.push(held);
        }
        let st = match base.filter(|_| keeps) {
            Some(b) => b,
            None => {
                let ro = vec![false; fields.len()];
                self.inline_struct(fields, ro, known)
            }
        };
        self.assembled(st, items, values, span)
    }

    pub(crate) fn given_parts(&self, x: &Expr) -> Vec<(String, Fact)> {
        let (Kind::Object(parts), Ty::Struct(st, _)) = (&x.kind, &x.ty) else {
            return vec![];
        };
        let fields = self.t.fields(*st);
        let given = parts.iter().filter_map(|p| match p {
            Part::Field(p, x) => {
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
        let x = self.expr(f.value, hint)?;
        if let Some(t) = hint
            && self.t.assignable(&x.ty, t)
        {
            return Ok(self.convert(x, t));
        }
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
            Ty::Void => return fail(x.span, "void-is-not-a-value", "void value"),
            _ => {}
        }
        let own = x.known.as_ref().filter(|k| !k.fresh && !k.is_empty());
        let ty = match own.map(|k| &k.vals[..]) {
            Some([Value::Bool(b)]) if x.ty == Ty::Bool => Ty::Is(*b),
            Some(all @ [Value::Str(_), ..]) => {
                let text = |v: &Value| match v {
                    Value::Str(s) => Some(s.to_string()),
                    _ => None,
                };
                let set = self.t.lit_set(all.iter().filter_map(text).collect());
                match x.ty {
                    Ty::Null(_) => Ty::Lits(set).or_null(),
                    _ => Ty::Lits(set),
                }
            }
            _ => x.ty.clone().value(),
        };
        let x = self.as_lits(x, Some(&ty));
        Ok(self.convert(x, &ty))
    }
}
