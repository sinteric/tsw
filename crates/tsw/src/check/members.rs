use oxc_ast::ast::{ComputedMemberExpression, Expression, NewExpression, StaticMemberExpression};
use oxc_span::Span;

use crate::ir::{Expr, Kind, Lib};
use crate::syntax::{ident_of, unparen};
use crate::types::{Ro, Ty};

use super::flow::Fact;
use super::generic::Early;
use super::{C, Check, fail};

impl<'s> Check<'s> {
    pub(crate) fn field(&self, ot: &Ty, name: &str, span: Span) -> C<(usize, Ty)> {
        let fields = match ot {
            Ty::Struct(i, _) => &self.t.structs[*i].fields,
            Ty::Variant(u, v, _) => &self.t.unions[*u].variants[*v].fields,
            Ty::Union(u, _) | Ty::Cases(u, _, _) => {
                return fail(
                    span,
                    "check-kind-first",
                    format!(
                        "{} may be any kind: switch on `.kind` before reading `.{name}`",
                        self.t.unions[*u].name
                    ),
                );
            }
            Ty::Null(_) => return self.maybe_null(ot, span),
            _ => return self.no_field(ot, name, span),
        };
        let Some(p) = fields.iter().position(|(n, _)| n == name) else {
            return self.no_field(ot, name, span);
        };
        let ty = &fields[p].1;
        Ok((
            p,
            if ot.parts_readonly() {
                ty.deep()
            } else {
                ty.clone()
            },
        ))
    }

    fn no_field<T>(&self, ot: &Ty, name: &str, span: Span) -> C<T> {
        fail(
            span,
            "known-field",
            format!("{} has no field `{name}`", self.name(ot)),
        )
    }

    pub(crate) fn maybe_null<T>(&self, t: &Ty, span: Span) -> C<T> {
        fail(
            span,
            "index-is-nullable",
            format!("{} may be null: check `!== null` first", self.name(t)),
        )
    }

    pub(crate) fn has_method(&self, ot: &Ty, name: &str) -> bool {
        self.t
            .class_of(ot)
            .is_some_and(|c| self.t.classes[c].methods.iter().any(|m| m.name == name))
    }

    pub(crate) fn private_ok(&self, ot: &Ty, name: &str, span: Span) -> C<()> {
        let Some(ci) = self.t.class_of(ot) else {
            return Ok(());
        };
        let class = &self.t.classes[ci];
        let fields = &self.t.structs[class.st].fields;
        let hidden = match fields.iter().position(|(n, _)| n == name) {
            Some(p) => class.private[p],
            None => class.methods.iter().any(|m| m.name == name && m.private),
        };
        if hidden && self.fr().class != Some(ci) {
            return fail(
                span,
                "private-stays-inside",
                format!("`{name}` is private to {}", self.name(ot)),
            );
        }
        Ok(())
    }

    pub(crate) fn object_of(&mut self, m: &'s StaticMemberExpression<'s>) -> C<Expr> {
        if m.optional {
            return fail(
                m.span,
                "no-optional-chaining",
                "optional chaining `?.` is not supported",
            );
        }
        let Expression::ThisExpression(t) = unparen(&m.object) else {
            return self.expr(&m.object, None);
        };
        let name = m.property.name.as_str();
        let me = self.this_value(t.span)?;
        if self.has_method(&me.ty, name) {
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

    pub(crate) fn static_member(&mut self, m: &'s StaticMemberExpression<'s>) -> C<Expr> {
        if ident_of(&m.object) == Some("Math") {
            return fail(m.span, "known-field", "Math constants are not supported");
        }
        let on = self.object_of(m)?;
        self.member_of(on, m)
    }

    pub(crate) fn member(&self, on: Expr, name: &str, span: Span) -> C<Expr> {
        if name == "length" && matches!(on.ty, Ty::Str | Ty::Lits(_) | Ty::Array(..)) {
            let on = match on.ty {
                Ty::Lits(_) => self.convert(on, &Ty::Str),
                _ => on,
            };
            let kind = Kind::Lib(Lib::Length, vec![on]);
            return Ok(Expr::new(kind, Ty::I64, span));
        }
        let (i, ty) = self.readable(&on.ty, name, span)?;
        Ok(Expr::new(Kind::Field(Box::new(on), i), ty, span))
    }

    pub(crate) fn member_of(&mut self, on: Expr, m: &'s StaticMemberExpression<'s>) -> C<Expr> {
        let x = self.member(on, m.property.name.as_str(), m.span)?;
        Ok(match self.path_of_member(m)? {
            Some(p) => self.narrowed(&p, x, true),
            None => x,
        })
    }

    fn path_of_member(
        &mut self,
        m: &'s StaticMemberExpression<'s>,
    ) -> C<Option<super::flow::Path<'s>>> {
        Ok(self.path_of(&m.object)?.map(|mut p| {
            p.names.push(m.property.name.as_str());
            p
        }))
    }

    pub(crate) fn readable(&self, ot: &Ty, name: &str, span: Span) -> C<(usize, Ty)> {
        if self.has_method(ot, name) {
            return fail(
                span,
                "no-detached-method",
                format!(
                    "methods cannot be taken as values: call it, `x.{name}(...)`; there are no detached methods or closures"
                ),
            );
        }
        self.private_ok(ot, name, span)?;
        if name == "kind"
            && let Ty::Union(u, _) | Ty::Variant(u, _, _) | Ty::Cases(u, _, _) = ot
        {
            return fail(
                span,
                "kind-is-not-a-value",
                format!(
                    "compare `.kind` with a string literal (`x.kind === \"...\"`) or switch on it; {} kinds are not values",
                    self.t.unions[*u].name
                ),
            );
        }
        self.field(ot, name, span)
    }

    pub(crate) fn index_get(&mut self, c: &'s ComputedMemberExpression<'s>) -> C<Expr> {
        if c.optional {
            return fail(
                c.span,
                "no-optional-chaining",
                "optional chaining `?.` is not supported",
            );
        }
        let on = self.expr(&c.object, None)?;
        let el = self.indexed(&on.ty, c.span)?.or_null();
        let at = self.expr_as(&c.expression, &Ty::I64)?;
        let kind = Kind::Index(Box::new(on), Box::new(at));
        let x = Expr::new(kind, el.ty, c.span).with(el.known);
        Ok(match self.path_of_index(c)? {
            Some(p) => self.narrowed(&p, x, true),
            None => x,
        })
    }

    pub(crate) fn indexed(&self, t: &Ty, span: Span) -> C<Fact> {
        match t {
            Ty::Array(..) => Ok(Fact::element(t)),
            Ty::Null(_) => self.maybe_null(t, span),
            _ => fail(
                span,
                "index-arrays",
                format!("cannot index {}", self.name(t)),
            ),
        }
    }

    pub(crate) fn new_expr(&mut self, x: &'s NewExpression<'s>) -> C<Expr> {
        let Expression::Identifier(id) = &x.callee else {
            return fail(x.span, "no-new-resource", "`new` needs a class name");
        };
        let name = id.name.as_str();
        let args = self.plain_args(&x.arguments, x.span)?;
        let types = x.type_arguments.as_deref();
        let (st, early): (Option<usize>, Early) =
            match self.generic_new(name, types, &args, x.span)? {
                Some((Ty::Struct(st, _), early)) => (Some(st), early),
                _ => (self.class_named(name), vec![]),
            };
        let Some(ci) = st.and_then(|st| self.t.structs[st].cls) else {
            return fail(
                x.span,
                "no-new-resource",
                format!("`{name}` is not a class"),
            );
        };
        if types.is_some() && !self.gtypes.contains_key(name) {
            return fail(
                x.span,
                "type-argument-count",
                format!("`{name}` has no type parameters: write `new {name}(...)`"),
            );
        }
        let class = std::rc::Rc::clone(&self.t.classes[ci]);
        let shown = format!("new {name}");
        let ps = &class.ctor_params;
        let out = self.arguments(&shown, Some(class.ctor), ps, &args, early, x.span)?;
        let ty = Ty::Struct(class.st, Ro::Mut);
        Ok(Expr::new(Kind::Call(class.ctor, out), ty, x.span))
    }

    fn class_named(&self, name: &str) -> Option<usize> {
        self.t
            .structs
            .iter()
            .position(|s| s.name == name && s.cls.is_some())
    }
}
