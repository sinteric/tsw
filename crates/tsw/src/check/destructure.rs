use std::ops::Range;

use oxc_ast::ast::{
    ArrayAssignmentTarget, ArrayAssignmentTargetElement, ArrayExpression, ArrayPattern,
    ArrayPatternElement, AssignmentExpression, AssignmentTarget, AssignmentTargetMaybeDefault,
    AssignmentTargetProperty, BindingPattern, Expression, ObjectAssignmentTarget, ObjectPattern,
    PropertyKey, VariableDeclarator,
};
use oxc_span::{GetSpan, Span};

use crate::fits::part;
use crate::ir::{Expr, Kind, Lib, LocalId, Moved, Part, Stmt, StmtKind};
use crate::syntax::unparen;
use crate::types::{Fields, Nil, Ro, Shape, Ty};

use super::assign::Change;
use super::expr::peel;
use super::flow::{Fact, Path};
use super::objlit::key_name;
use super::records::number_key;
use super::regex::MATCH;
use super::stmt::NewVar;
use super::widen::Origin;
use super::{C, Check, fail};

const RULE: &str = "destructure-names";

pub(crate) struct From<'s> {
    x: Expr,
    path: Option<Path<'s>>,
    origin: Option<Origin<'s>>,
    frozen: bool,
}

impl<'s> From<'s> {
    pub(crate) fn value(x: Expr, origin: Option<Origin<'s>>) -> Self {
        From {
            x,
            path: None,
            origin,
            frozen: false,
        }
    }

    pub(crate) fn item(x: Expr, origin: Origin<'s>, frozen: bool) -> Self {
        From {
            x,
            path: None,
            origin: Some(origin),
            frozen,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Holds {
    Always,
    Changes,
    Given,
}

impl Holds {
    pub(crate) fn of(mutable: bool) -> Holds {
        match mutable {
            true => Holds::Changes,
            false => Holds::Always,
        }
    }
}

struct Source<'s> {
    id: LocalId,
    ty: Ty,
    path: Option<Path<'s>>,
    origin: Option<Origin<'s>>,
    frozen: bool,
}

impl<'s> Source<'s> {
    fn whole(&self, span: Span) -> Expr {
        Expr::new(Kind::Local(self.id), self.ty.clone(), span)
    }

    fn part(&self, name: &'s str) -> Option<Path<'s>> {
        self.path.clone().map(|mut p| {
            p.names.push(name);
            p
        })
    }
}

fn each_value<'s>(a: &'s ArrayExpression<'s>) -> Option<Vec<&'s Expression<'s>>> {
    a.elements.iter().map(|e| e.as_expression()).collect()
}

fn literal_of<'s>(e: Option<&'s Expression<'s>>) -> Option<Vec<&'s Expression<'s>>> {
    match e.map(unparen) {
        Some(Expression::ArrayExpression(a)) => each_value(a),
        _ => None,
    }
}

impl<'s> Check<'s> {
    pub(crate) fn destructure(
        &mut self,
        d: &'s VariableDeclarator<'s>,
        holds: Holds,
        out: &mut Vec<Stmt>,
    ) -> C<()> {
        let Some(init) = &d.init else {
            return fail(d.span, RULE, "a pattern takes a value apart: give it one");
        };
        if let (BindingPattern::ArrayPattern(ap), None, Some(vals)) =
            (&d.id, &d.type_annotation, literal_of(Some(init)))
            && ap.rest.is_none()
        {
            let parts = self.each_apart(&vals, ap.elements.len(), ap.span, out)?;
            for ((el, x), v) in ap.elements.iter().zip(parts).zip(&vals) {
                if let Some(p) = el.as_binding_pattern() {
                    let from = From::value(x, Some(Origin::of(v)));
                    self.bind(p, from, holds, out)?;
                }
            }
            return Ok(());
        }
        if let (BindingPattern::ArrayPattern(ap), Expression::AwaitExpression(a)) =
            (&d.id, unparen(init))
            && ap.rest.is_none()
        {
            let named = |el: &ArrayPatternElement<'_>| !el.is_elision();
            self.note_places(a, ap.elements.iter().map(named).collect());
        }
        let written = match &d.type_annotation {
            Some(ta) => Some(self.resolve(&ta.type_annotation)?),
            None => None,
        };
        let from = self.source_code(init, written.as_ref())?;
        self.bind(&d.id, from, holds, out)
    }

    fn source_code(&mut self, init: &'s Expression<'s>, written: Option<&Ty>) -> C<From<'s>> {
        let x = self.initial(init, written)?;
        let frozen = self.alias_frozen(init, &x.ty)?;
        let path = match written {
            None => self.path_of(init)?,
            Some(_) => None,
        };
        let origin = written.is_none().then(|| Origin::of(init));
        Ok(From {
            x,
            path,
            origin,
            frozen,
        })
    }

    fn each_apart(
        &mut self,
        vals: &[&'s Expression<'s>],
        names: usize,
        span: Span,
        out: &mut Vec<Stmt>,
    ) -> C<Vec<Expr>> {
        if names > vals.len() {
            return fail(
                span,
                RULE,
                format!(
                    "this list has {} value(s), and the pattern names {names}",
                    vals.len()
                ),
            );
        }
        let mut parts = vec![];
        for v in vals {
            let x = self.expr(v, None)?;
            let known = x.known.clone();
            let ty = match x.ty.clone() {
                Ty::NullLit => return null_needs_type(v.span()),
                t if self.holds_nothing(&t) => {
                    return fail(v.span(), "void-is-not-a-value", "void value");
                }
                t => t.value(),
            };
            let id = self.new_local(ty.clone());
            let kind = StmtKind::Let(id, self.convert(x, &ty));
            let span = v.span();
            out.push(Stmt { kind, span });
            parts.push(Expr::new(Kind::Local(id), ty, span).with(known));
        }
        Ok(parts)
    }

    pub(crate) fn bind(
        &mut self,
        p: &'s BindingPattern<'s>,
        from: From<'s>,
        holds: Holds,
        out: &mut Vec<Stmt>,
    ) -> C<()> {
        let b = match p {
            BindingPattern::BindingIdentifier(b) => b,
            BindingPattern::ObjectPattern(op) => return self.bind_fields(op, from, holds, out),
            BindingPattern::ArrayPattern(ap) => return self.bind_elements(ap, from, holds, out),
            BindingPattern::AssignmentPattern(a) => {
                let from = self.or_default(from, &a.right)?;
                return self.bind(&a.left, from, holds, out);
            }
        };
        let From {
            x, frozen, origin, ..
        } = from;
        let mutable = match holds {
            Holds::Always => false,
            Holds::Changes => true,
            Holds::Given => self.is_set(b),
        };
        let ty = match x.ty.clone() {
            Ty::NullLit => return null_needs_type(b.span),
            t if mutable => t.value(),
            t => t,
        };
        let new = NewVar {
            mutable,
            read: self.is_an_element(&x),
            known: x.known.clone().filter(|k| !(mutable && k.fresh)),
            frozen: frozen && super::kept_in_env(&ty),
            loose: x.loose
                || x.ty == Ty::I64 && origin.as_ref().is_some_and(|o| self.loose_origin(o)),
            ..NewVar::constant()
        };
        self.note_origin(b, origin);
        self.let_value(x, &ty, b, &new, b.span, out);
        Ok(())
    }

    fn or_default(&mut self, from: From<'s>, or: &'s Expression<'s>) -> C<From<'s>> {
        let x = peel(from.x);
        let ty = match x.ty.clone() {
            Ty::Null(t, Nil::Missing) => *t,
            Ty::Null(..) | Ty::NullLit => {
                return fail(
                    or.span(),
                    RULE,
                    "a default fills in for a value that is missing, and this one may also be `null`: name it without a default and use `??`",
                );
            }
            _ => return no_default(or.span()),
        };
        let or = self.expr_as(or, &ty)?;
        let span = x.span;
        let kind = Kind::OrElse(Box::new([x, or]));
        Ok(From {
            x: Expr::new(kind, ty, span),
            path: None,
            ..from
        })
    }

    fn or_group(&mut self, from: From<'s>, or: &'s Expression<'s>) -> C<From<'s>> {
        let x = match &from.x.ty {
            Ty::Null(t, _) => Expr {
                ty: Ty::Null(t.clone(), Nil::Missing),
                ..from.x
            },
            _ => from.x,
        };
        self.or_default(From { x, ..from }, or)
    }

    fn source(&mut self, from: From<'s>, out: &mut Vec<Stmt>) -> C<Source<'s>> {
        let From {
            x,
            path,
            origin,
            frozen,
        } = from;
        let x = self.apparent(x);
        if let Ty::Null(..) = x.ty {
            return self.maybe_null(&x.ty, x.span);
        }
        let held = self.held(x, out);
        let Kind::Local(id) = held.kind else {
            unreachable!("a held value is a local")
        };
        Ok(Source {
            id,
            ty: held.ty,
            path,
            origin,
            frozen,
        })
    }

    fn source_list(
        &mut self,
        from: From<'s>,
        most: Option<usize>,
        out: &mut Vec<Stmt>,
    ) -> C<Source<'s>> {
        let x = self.apparent(from.x);
        let text = matches!(x.ty, Ty::Str | Ty::Lits(_));
        if !text && !self.walkable(&x.ty) && !self.has_walk(&x.ty) {
            return self.source(From { x, ..from }, out);
        }
        let x = self.first_listed(x, most)?;
        self.source(From::value(x, None), out)
    }

    fn bind_fields(
        &mut self,
        op: &'s ObjectPattern<'s>,
        from: From<'s>,
        holds: Holds,
        out: &mut Vec<Stmt>,
    ) -> C<()> {
        let src = self.source(from, out)?;
        for p in &op.properties {
            let part = self.field_of(&src, &p.key, p.span)?;
            self.bind(&p.value, part, holds, out)?;
        }
        if let Some(r) = &op.rest {
            let named = op.properties.iter().filter_map(|p| key_name(&p.key));
            let part = self.other_fields(&src, &named.collect::<Vec<_>>(), r.span)?;
            self.bind(&r.argument, part, holds, out)?;
        }
        Ok(())
    }

    fn bind_elements(
        &mut self,
        ap: &'s ArrayPattern<'s>,
        from: From<'s>,
        holds: Holds,
        out: &mut Vec<Stmt>,
    ) -> C<()> {
        let most = ap.rest.is_none().then_some(ap.elements.len());
        let src = self.source_list(from, most, out)?;
        self.is_list(&src.ty, ap.span)?;
        for (i, el) in ap.elements.iter().enumerate() {
            let (p, or) = match el {
                ArrayPatternElement::Elision(_) => continue,
                ArrayPatternElement::AssignmentPattern(a) => (&a.left, Some(&a.right)),
                el => (el.to_binding_pattern(), None),
            };
            let part = self.element_of(&src, i, or, el.span())?;
            self.bind(p, part, holds, out)?;
        }
        if let Some(r) = &ap.rest {
            let part = self.rest_of(&src, ap.elements.len(), r.span)?;
            self.bind(&r.argument, part, holds, out)?;
        }
        Ok(())
    }

    fn is_list(&self, t: &Ty, span: Span) -> C<()> {
        match t {
            t if self.t.tuple(t).is_some() => Ok(()),
            Ty::Array(..) => Ok(()),
            t if self.patterned(t) == Some(MATCH) => Ok(()),
            t => {
                let say = format!(
                    "`[ ... ]` takes elements from an array, not {}",
                    self.name(t)
                );
                fail(span, RULE, say)
            }
        }
    }

    fn field_of(&mut self, src: &Source<'s>, key: &'s PropertyKey<'s>, span: Span) -> C<From<'s>> {
        let Some(name) = key_name(key) else {
            if let (Some(n), Some(own)) = (number_key(key), self.record_here(&src.ty, span)) {
                let x = self.record_member(&own, src.whole(span), &n.to_string(), span)?;
                return Ok(From {
                    x,
                    path: None,
                    origin: src.origin.as_ref().map(Origin::element),
                    frozen: src.frozen,
                });
            }
            return fail(key.span(), RULE, "name the field: `const { a } = p`");
        };
        let x = self.member(src.whole(span), name, span)?;
        let path = src.part(name).filter(|_| !self.getters.contains(&span));
        let origin = match self.value_of_field(&src.ty, name) {
            Some(v) => Some(Origin::of(v)),
            None => src.origin.as_ref().map(|o| o.field(name)),
        };
        let x = match &path {
            Some(p) => self.narrowed(p, x, true),
            None => x,
        };
        Ok(From {
            x,
            path,
            origin,
            frozen: src.frozen,
        })
    }

    fn element_of(
        &mut self,
        src: &Source<'s>,
        i: usize,
        or: Option<&'s Expression<'s>>,
        span: Span,
    ) -> C<From<'s>> {
        if self.t.tuple(&src.ty).is_some() {
            return self.value_of_tuple(src, i, or, span);
        }
        let origin = src.origin.as_ref().map(Origin::element);
        let list = self.match_texts(src.whole(span));
        let of_match = self.patterned(&src.ty) == Some(MATCH);
        let list = match self.surely_at(list, i as f64, span)? {
            Ok(x) => {
                let from = From {
                    x,
                    path: None,
                    origin,
                    frozen: src.frozen,
                };
                return match or {
                    Some(or) if of_match => self.or_group(from, or),
                    Some(or) => self.or_default(from, or),
                    None => Ok(from),
                };
            }
            Err(list) => list,
        };
        let el = Fact::element(&list.ty);
        let at = Expr::new(Kind::Int(i as i128), Ty::I64, span);
        let kind = Kind::Index(Box::new(list), Box::new(at));
        let maybe = el.clone().or_null();
        let x = Expr::new(kind, maybe.ty, span).with(maybe.known);
        if let Some(or) = or {
            if el.ty.nil() == Some(Nil::Null) && !of_match {
                return fail(
                    or.span(),
                    RULE,
                    "a default fills in for a missing element, and here an element may also be `null`: name it without a default and use `??`",
                );
            }
            let ty = el.ty.there().clone();
            let or = self.expr_as(or, &ty)?;
            let kind = Kind::OrElse(Box::new([x, or]));
            return Ok(From {
                x: Expr::new(kind, ty, span),
                path: None,
                origin,
                frozen: src.frozen,
            });
        }
        let path = src.part(self.alloc.alloc_str(&i.to_string()));
        let x = match &path {
            Some(p) => self.narrowed(p, x, true),
            None => x,
        };
        Ok(From {
            x,
            path,
            origin,
            frozen: src.frozen,
        })
    }

    fn value_of_tuple(
        &mut self,
        src: &Source<'s>,
        i: usize,
        or: Option<&'s Expression<'s>>,
        span: Span,
    ) -> C<From<'s>> {
        let x = self.tuple_at(src.whole(span), i as f64, span)?;
        let name: &str = self.alloc.alloc_str(&i.to_string());
        let path = src.part(name);
        let x = match &path {
            Some(p) => self.narrowed(p, x, true),
            None => x,
        };
        let from = From {
            x,
            path,
            origin: src.origin.as_ref().map(|o| o.field(name)),
            frozen: src.frozen,
        };
        match or {
            Some(or) => self.or_default(from, or),
            None => Ok(from),
        }
    }

    fn rest_of(&mut self, src: &Source<'s>, from: usize, span: Span) -> C<From<'s>> {
        if let Some((st, _)) = self.t.tuple(&src.ty) {
            return self.rest_of_tuple(src, from..self.t.fields(st).len(), span);
        }
        let at = Expr::new(Kind::Int(from as i128), Ty::I64, span);
        let list = self.match_texts(src.whole(span));
        let left = list
            .ty
            .spots()
            .map(|s| s.iter().skip(from).cloned().collect());
        let el = Fact::element(&list.ty);
        let ty = match left {
            Some(left) => Ty::fixed_list(&el.ty, el.known, left),
            None => el.list(),
        };
        let kind = Kind::Lib(Lib::Slice, vec![list, at]);
        Ok(From {
            x: Expr::new(kind, ty, span),
            path: None,
            origin: src.origin.clone(),
            frozen: src.frozen,
        })
    }

    fn rest_of_tuple(&mut self, src: &Source<'s>, left: Range<usize>, span: Span) -> C<From<'s>> {
        if left.is_empty() {
            return fail(
                span,
                RULE,
                format!("{} has no value left for `...`", self.name(&src.ty)),
            );
        }
        let mut values = vec![];
        for i in left {
            values.push(self.tuple_at(src.whole(span), i as f64, span)?);
        }
        Ok(From {
            x: self.made_tuple(values, span),
            path: None,
            origin: None,
            frozen: src.frozen,
        })
    }

    fn other_fields(&mut self, src: &Source<'s>, named: &[&str], span: Span) -> C<From<'s>> {
        let Ty::Struct(st, ro) = src.ty else {
            return self.not_in_all(&src.ty, "...", span);
        };
        if self.t.structs[st].shape != Shape::Object {
            return fail(
                span,
                RULE,
                format!(
                    "`...` takes the other fields of an object, not of {}",
                    self.name(&src.ty)
                ),
            );
        }
        if self.t.structs[st].own.is_some() {
            let text = match self.t.record(&src.ty) {
                Some(_) => format!(
                    "copy {} and take the keys out of the copy, `const rest = {{ ...r }}; delete rest.a;`",
                    self.name(&src.ty)
                ),
                None => format!("{} has methods and no fields to take", self.name(&src.ty)),
            };
            return fail(span, RULE, text);
        }
        self.no_methods_left(st, span)?;
        let mut out = Fields::default();
        let mut pairs = vec![];
        for (i, (n, t)) in self.t.fields(st).iter().enumerate() {
            if named.contains(&n.as_str()) || self.t.public_field(st, n).is_none() {
                continue;
            }
            pairs.push(Moved::new(i, out.all.len()));
            let t = part(t, ro);
            out.known.push(self.t.field_known(st, i).cloned());
            out.push(n.clone(), t, false, self.t.left_out(st, i));
        }
        let to = self.inline_struct(out);
        let kind = Kind::Object(vec![Part::Some(src.whole(span), pairs)]);
        Ok(From {
            x: Expr::new(kind, Ty::Struct(to, Ro::Mut), span),
            path: None,
            origin: src.origin.clone(),
            frozen: false,
        })
    }

    pub(crate) fn assign_parts(
        &mut self,
        a: &'s AssignmentExpression<'s>,
        out: &mut Vec<Stmt>,
    ) -> C<()> {
        if let (AssignmentTarget::ArrayAssignmentTarget(t), Some(vals)) =
            (&a.left, literal_of(Some(&a.right)))
            && t.rest.is_none()
        {
            let parts = self.each_apart(&vals, t.elements.len(), t.span, out)?;
            for (el, x) in t.elements.iter().zip(parts) {
                let Some((to, or)) = target_of(el) else {
                    continue;
                };
                let from = From::value(x, None);
                let from = match or {
                    Some(or) => self.or_default(from, or)?,
                    None => from,
                };
                self.assign_to(to, from, a.span, out)?;
            }
            return Ok(());
        }
        let from = self.source_code(&a.right, None)?;
        self.assign_to(&a.left, from, a.span, out)
    }

    fn assign_to(
        &mut self,
        t: &'s AssignmentTarget<'s>,
        from: From<'s>,
        span: Span,
        out: &mut Vec<Stmt>,
    ) -> C<()> {
        match t {
            AssignmentTarget::ArrayAssignmentTarget(t) => self.assign_elements(t, from, out),
            AssignmentTarget::ObjectAssignmentTarget(t) => self.assign_fields(t, from, out),
            t => self
                .change(
                    t.to_simple_assignment_target(),
                    Change::made(from.x),
                    span,
                    out,
                )
                .map(|_| ()),
        }
    }

    fn assign_elements(
        &mut self,
        t: &'s ArrayAssignmentTarget<'s>,
        from: From<'s>,
        out: &mut Vec<Stmt>,
    ) -> C<()> {
        let most = t.rest.is_none().then_some(t.elements.len());
        let src = self.source_list(from, most, out)?;
        self.is_list(&src.ty, t.span)?;
        for (i, el) in t.elements.iter().enumerate() {
            if let Some((to, or)) = target_of(el) {
                let part = self.element_of(&src, i, or, el.span())?;
                self.assign_to(to, part, el.span(), out)?;
            }
        }
        if let Some(r) = &t.rest {
            let part = self.rest_of(&src, t.elements.len(), r.span)?;
            self.assign_to(&r.target, part, r.span, out)?;
        }
        Ok(())
    }

    fn assign_fields(
        &mut self,
        t: &'s ObjectAssignmentTarget<'s>,
        from: From<'s>,
        out: &mut Vec<Stmt>,
    ) -> C<()> {
        let src = self.source(from, out)?;
        let mut named = vec![];
        for p in &t.properties {
            match p {
                AssignmentTargetProperty::AssignmentTargetPropertyIdentifier(p) => {
                    let name = p.binding.name.as_str();
                    named.push(name);
                    let mut x = self.member(src.whole(p.span), name, p.span)?;
                    if let Some(or) = &p.init {
                        x = self.or_default(From::value(x, None), or)?.x;
                    }
                    self.change_local(&p.binding, Change::made(x), p.span, out)?;
                }
                AssignmentTargetProperty::AssignmentTargetPropertyProperty(p) => {
                    let mut part = self.field_of(&src, &p.name, p.span)?;
                    let to = match &p.binding {
                        AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(d) => {
                            part = self.or_default(part, &d.init)?;
                            &d.binding
                        }
                        to => to.to_assignment_target(),
                    };
                    named.extend(key_name(&p.name));
                    self.assign_to(to, part, p.span, out)?;
                }
            }
        }
        if let Some(r) = &t.rest {
            let part = self.other_fields(&src, &named, r.span)?;
            self.assign_to(&r.target, part, r.span, out)?;
        }
        Ok(())
    }
}

type Slot<'s> = (&'s AssignmentTarget<'s>, Option<&'s Expression<'s>>);

fn target_of<'s>(el: &'s ArrayAssignmentTargetElement<'s>) -> Option<Slot<'s>> {
    Some(match el {
        ArrayAssignmentTargetElement::Elision(_) => return None,
        ArrayAssignmentTargetElement::AssignmentTargetWithDefault(d) => (&d.binding, Some(&d.init)),
        el => (el.to_assignment_target(), None),
    })
}

fn null_needs_type<T>(span: Span) -> C<T> {
    fail(
        span,
        "null-with-a-type",
        "`null` needs a type: `let x: T | null = null`",
    )
}

fn no_default<T>(span: Span) -> C<T> {
    fail(
        span,
        RULE,
        "this value is always there, so the default is never used: drop it",
    )
}
