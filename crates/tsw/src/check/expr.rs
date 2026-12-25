use oxc_ast::ast::{
    ArrayExpression, ArrayExpressionElement, ComputedMemberExpression, ConditionalExpression,
    Expression, IdentifierReference, LogicalExpression, LogicalOperator, ObjectExpression,
    ObjectPropertyKind, PropertyKey, TSNonNullExpression, TemplateLiteral, UnaryExpression,
    UnaryOperator,
};
use oxc_semantic::SymbolId;
use oxc_span::{GetSpan, Span};

use crate::ir::{Bit, Expr, Kind, Piece};
use crate::known::{Known, Value};
use crate::syntax::{flexible, unparen};
use crate::types::{Ro, Ty};

use super::cond::Test;
use super::flow::{Fact, Path};
use super::held::Held;
use super::infer::Code;
use super::resolve::too_deep_msg;
use super::{C, Check, Fail, Frame, Name, Var, fail, fail_fix};

struct Shape {
    fields: Vec<(String, Ty)>,
    ty: Ty,
    tag: Option<usize>,
}

pub(crate) fn root_ident<'s>(e: &'s Expression<'s>) -> Option<&'s IdentifierReference<'s>> {
    let mut cur = unparen(e);
    loop {
        cur = match cur {
            Expression::StaticMemberExpression(m) => unparen(&m.object),
            Expression::ComputedMemberExpression(m) => unparen(&m.object),
            Expression::TSNonNullExpression(x) => unparen(&x.expression),
            Expression::Identifier(id) => return Some(id),
            _ => return None,
        };
    }
}

pub(crate) fn peel(x: Expr) -> Expr {
    match x.kind {
        Kind::Narrow(inner, _) if matches!(inner.ty, Ty::Null(_)) => Expr {
            known: x.known,
            ..*inner
        },
        kind => Expr { kind, ..x },
    }
}

fn inner(exp: Option<&Ty>) -> Option<&Ty> {
    match exp {
        Some(Ty::Null(t)) => Some(t),
        t => t,
    }
}

const NULL_LEFT: &str = "`null ??` always gives its right side: write that alone";

impl<'s> Check<'s> {
    pub(crate) fn expr(&mut self, e: &'s Expression<'s>, exp: Option<&Ty>) -> C<Expr> {
        let x = self.expr_in(e, exp)?;
        if x.ty.too_deep() {
            return fail(e.span(), "type-depth", too_deep_msg());
        }
        self.note_num(e.span(), &x.ty);
        Ok(x)
    }

    fn expr_in(&mut self, e: &'s Expression<'s>, exp: Option<&Ty>) -> C<Expr> {
        if let Some(Ty::Fn(k)) = inner(exp)
            && let Some(x) = self.fn_value(e, *k)?
        {
            return Ok(x);
        }
        match e {
            Expression::ParenthesizedExpression(p) => self.expr(&p.expression, exp),
            Expression::NumericLiteral(n) => self.number(n, exp, false, n.span),
            Expression::BooleanLiteral(b) => {
                let known = Some(Known::one(Value::Bool(b.value)));
                Ok(Expr::new(Kind::Bool(b.value), Ty::Bool, b.span).with(known))
            }
            Expression::NullLiteral(n) => {
                let ty = match exp {
                    Some(t @ Ty::Null(_)) => t.clone(),
                    _ => Ty::NullLit,
                };
                Ok(Expr::new(Kind::Null, ty, n.span))
            }
            Expression::StringLiteral(s) => self.text_lit(s, exp),
            Expression::TemplateLiteral(t) => self.template(t),
            Expression::Identifier(id) => self.ident_value(id, exp),
            Expression::UnaryExpression(u) => self.unary(u, exp),
            Expression::BinaryExpression(b) => self.binary(b, exp),
            Expression::LogicalExpression(l) => self.logical(l, exp),
            Expression::ConditionalExpression(c) => self.ternary(c, exp),
            Expression::StaticMemberExpression(m) => self.static_member(m),
            Expression::ComputedMemberExpression(c) => self.index_get(c),
            Expression::CallExpression(c) => self.call(c, exp),
            Expression::ObjectExpression(o) => self.object(o, exp),
            Expression::ArrayExpression(a) => self.array(a, exp),
            Expression::NewExpression(x) => self.new_expr(x),
            Expression::ThisExpression(x) => {
                self.this_ready(x.span)?;
                self.this_value(x.span)
            }
            Expression::ArrowFunctionExpression(x) => {
                self.untyped_value(Code::Arrow(x, None), None)
            }
            Expression::AwaitExpression(a) => self.await_inside(a),
            Expression::ChainExpression(ch) => self.optional_chain(ch),
            Expression::TSNonNullExpression(x) => self.not_null(x, exp),
            other => refused(other),
        }
    }

    pub(crate) fn local_ty(&self, id: usize) -> &Ty {
        &self.fr().locals[id].ty
    }

    pub(crate) fn lookup(&mut self, id: &IdentifierReference<'s>) -> C<Option<Name>> {
        let Some(sym) = self.symbol(id) else {
            return Ok(None);
        };
        let found = self.find(sym, self.frames.len() - 1, id.span)?;
        if found.is_none() && self.scoping.symbol_scope_id(sym) != self.scoping.root_scope_id() {
            return self.too_early(sym, id);
        }
        Ok(found)
    }

    fn too_early<T>(&self, sym: SymbolId, id: &IdentifierReference<'s>) -> C<T> {
        let n = id.name.as_str();
        let why = if self.scoping.symbol_flags(sym).is_function() {
            format!("`{n}` uses values that are declared below this line: call it after them")
        } else {
            format!("`{n}` is declared below this line: move its declaration up")
        };
        fail(id.span, "known-name", why)
    }

    pub(crate) fn path_of(&mut self, e: &'s Expression<'s>) -> C<Option<Path<'s>>> {
        Ok(match unparen(e) {
            Expression::Identifier(id) => match self.lookup(id)? {
                Some(Name::Var(v)) => Some(Path {
                    root: v.id,
                    names: vec![],
                }),
                _ => None,
            },
            Expression::ThisExpression(_) => self.fr().this.map(|root| Path {
                root,
                names: vec![],
            }),
            Expression::TSNonNullExpression(x) => self.path_of(&x.expression)?,
            Expression::StaticMemberExpression(m) if !m.optional => {
                self.path_of(&m.object)?.map(|mut p| {
                    p.names.push(m.property.name.as_str());
                    p
                })
            }
            Expression::ComputedMemberExpression(c) => self.path_of_index(c)?,
            _ => None,
        })
    }

    pub(crate) fn path_of_index(
        &mut self,
        c: &'s ComputedMemberExpression<'s>,
    ) -> C<Option<Path<'s>>> {
        let Some(name) = self.index_name(c)? else {
            return Ok(None);
        };
        Ok(self.path_of(&c.object)?.map(|mut p| {
            p.names.push(name);
            p
        }))
    }

    fn index_name(&mut self, c: &'s ComputedMemberExpression<'s>) -> C<Option<&'s str>> {
        let name = match unparen(&c.expression) {
            Expression::NumericLiteral(n) => n.value.to_string(),
            Expression::Identifier(id) => match self.lookup(id)? {
                Some(Name::Var(v)) if !v.mutable => format!("#{}", v.id),
                _ => return Ok(None),
            },
            _ => return Ok(None),
        };
        Ok(Some(self.alloc.alloc_str(&name)))
    }

    pub(crate) fn narrowed(&self, p: &Path<'s>, x: Expr, check: bool) -> Expr {
        let Some(f) = self.fr().flow.get(p) else {
            return x;
        };
        let known = f.known.clone().or_else(|| x.known.clone());
        let known = known.map(|k| Known {
            sure: k.sure && !check,
            ..k
        });
        if f.ty == x.ty {
            return x.with(known);
        }
        let span = x.span;
        Expr::new(Kind::Narrow(Box::new(x), check), f.ty.clone(), span).with(known)
    }

    pub(crate) fn var_value(&self, v: &Var, span: Span) -> Expr {
        let l = &self.fr().locals[v.id];
        let x = Expr::new(Kind::Local(v.id), l.ty.clone(), span).with(v.known.clone());
        let p = Path {
            root: v.id,
            names: vec![],
        };
        self.narrowed(&p, x, l.cell)
    }

    fn ident_value(&mut self, id: &'s IdentifierReference<'s>, exp: Option<&Ty>) -> C<Expr> {
        let n = id.name.as_str();
        if n == "undefined" {
            return fail(
                id.span,
                "no-undefined",
                "`undefined` does not exist here: use `null`",
            );
        }
        match self.lookup(id)? {
            Some(Name::Bad) => return Err(Fail::Told),
            Some(Name::Lam(k)) => return self.local_fn_value(k, id.span),
            Some(Name::Var(v)) => {
                let x = self.var_value(&v, id.span);
                return Ok(self.as_lits(x, exp));
            }
            None => {}
        }
        if self.gcx.get(n).is_some() {
            return fail(
                id.span,
                "type-parameter-not-value",
                format!(
                    "`{n}` is a type parameter, not a value: take a value of type `{n}` as a parameter"
                ),
            );
        }
        if let Some(k) = self.const_names.get(n).copied() {
            return self.const_use(k, exp, id.span);
        }
        fail(id.span, "known-name", format!("unknown `{n}`"))
    }

    fn unary(&mut self, u: &'s UnaryExpression<'s>, exp: Option<&Ty>) -> C<Expr> {
        match u.operator {
            UnaryOperator::UnaryNegation => {
                if let Expression::NumericLiteral(n) = unparen(&u.argument) {
                    return self.number(n, exp, true, u.span);
                }
                let x = self.expr(&u.argument, exp)?;
                match &x.ty {
                    Ty::Num(_) => {}
                    Ty::Dec => {
                        let fix = format!("({}).neg()", self.text(u.argument.span()));
                        return fail_fix(
                            u.span,
                            "decimal-methods",
                            format!("unary `-` does not work on decimal: write `{fix}`"),
                            Some((u.span, fix)),
                        );
                    }
                    t => {
                        return fail(
                            u.span,
                            "known-operator",
                            format!("cannot negate {}", self.name(t)),
                        );
                    }
                }
                let ty = x.ty.clone();
                Ok(Expr::new(Kind::Neg(Box::new(x)), ty, u.span))
            }
            UnaryOperator::LogicalNot => {
                let Test { x, yes, no } = self.not_test(u)?;
                self.f().flow = self.join(yes, no);
                Ok(x)
            }
            UnaryOperator::BitwiseNot => {
                let hint = exp.filter(|t| t.int().is_some());
                let x = self.expr(&u.argument, hint)?;
                if x.ty.int().is_none() {
                    return fail(
                        u.span,
                        "known-operator",
                        format!("`~` is for integer types, not {}", self.name(&x.ty)),
                    );
                }
                let ty = x.ty.clone();
                Ok(Expr::new(Kind::Flip(Box::new(x)), ty, u.span))
            }
            UnaryOperator::Typeof => fail(
                u.span,
                "known-operator",
                "`typeof` is not allowed: types are known statically; use `=== null` or `.kind`",
            ),
            _ => fail(
                u.span,
                "known-operator",
                "this unary operator is not allowed",
            ),
        }
    }

    pub(crate) fn arm(&mut self, e: &'s Expression<'s>, t: &Ty) -> C<Expr> {
        if let Expression::ConditionalExpression(c) = unparen(e) {
            return self.either(c, Some(t).filter(|t| **t != Ty::NullLit));
        }
        let inner = inner(Some(t)).unwrap_or(t);
        let tagged = matches!(inner, Ty::Union(..) | Ty::Variant(..) | Ty::Cases(..));
        let hint = match (t.plain_lits(), unparen(e)) {
            (Some(set), Expression::StringLiteral(s)) => {
                let known = s
                    .value
                    .as_str()
                    .is_some_and(|v| self.t.lit_index(set, v).is_some());
                known.then_some(t)
            }
            (Some(_), _) => None,
            (None, Expression::ObjectExpression(_)) if tagged => None,
            (None, Expression::LogicalExpression(_)) => None,
            _ if *t == Ty::NullLit => None,
            _ => Some(t),
        };
        let mut x = self.expr(e, hint)?;
        if matches!(x.kind, Kind::Null) {
            x.ty = Ty::NullLit;
        }
        Ok(x)
    }

    pub(crate) fn both_types(&self, x: &Ty, y: &Ty) -> Option<Ty> {
        let text = Ty::Str;
        let maybe = Ty::Str.or_null();
        let fit = |t: &Ty| self.t.assignable(x, t) && self.t.assignable(y, t);
        Some(match (x, y) {
            (Ty::NullLit, y) => y.clone().or_null(),
            (x, Ty::NullLit) => x.clone().or_null(),
            (x, y) if self.t.assignable(y, x) => x.clone(),
            (x, y) if self.t.assignable(x, y) => y.clone(),
            _ if fit(&text) => text,
            _ if fit(&maybe) => maybe,
            (Ty::Null(t), y) if self.t.assignable(t, y) => y.clone().or_null(),
            (x, Ty::Null(t)) if self.t.assignable(t, x) => x.clone().or_null(),
            _ => return None,
        })
    }

    pub(crate) fn meet(&self, a: &Expr, b: &Expr) -> C<Ty> {
        let (x, y) = (a.ty.clone().value(), b.ty.clone().value());
        if let Some(t) = self.both_types(&x, &y) {
            return Ok(t);
        }
        let probe = Expr::new(Kind::Null, y, b.span);
        Ok(self.fit(probe, &x, b.span)?.ty)
    }

    fn ternary(&mut self, c: &'s ConditionalExpression<'s>, exp: Option<&Ty>) -> C<Expr> {
        let Some(want) = exp else {
            return self.either(c, None);
        };
        let Test { x: test, yes, no } = self.cond(&c.test)?;
        self.f().flow = yes;
        let a = self.expr_as(&c.consequent, want)?;
        let after = std::mem::replace(&mut self.f().flow, no);
        let b = self.expr_as(&c.alternate, want)?;
        self.join_flow(after);
        let known = self.known_either(&a, &b);
        let kind = Kind::Pick(Box::new([test, a, b]));
        Ok(Expr::new(kind, want.clone(), c.span).with(known))
    }

    fn either(&mut self, c: &'s ConditionalExpression<'s>, hint: Option<&Ty>) -> C<Expr> {
        let Test { x: test, yes, no } = self.cond(&c.test)?;
        let swap = flexible(self.src, &c.consequent) && !flexible(self.src, &c.alternate);
        let ((first, f1), (second, f2)) = if swap {
            ((&c.alternate, no), (&c.consequent, yes))
        } else {
            ((&c.consequent, yes), (&c.alternate, no))
        };
        self.f().flow = f1;
        let x = self.arm(first, hint.unwrap_or(&Ty::NullLit))?;
        let after = std::mem::replace(&mut self.f().flow, f2);
        let near = match (hint, &x.ty) {
            (Some(t), Ty::NullLit) => t.clone(),
            (_, t) => t.clone().value(),
        };
        let y = self.arm(second, &near)?;
        self.join_flow(after);
        let known = self.known_either(&x, &y);
        let ty = match self.meet(&x, &y)? {
            Ty::NullLit => {
                return fail(
                    c.span,
                    "null-with-a-type",
                    "conditional needs a type annotation",
                );
            }
            t => t,
        };
        let (x, y) = (self.convert(x, &ty), self.convert(y, &ty));
        let (a, b) = if swap { (y, x) } else { (x, y) };
        Ok(Expr::new(Kind::Pick(Box::new([test, a, b])), ty, c.span).with(known))
    }

    fn known_either(&self, a: &Expr, b: &Expr) -> Option<Known> {
        let (a, b) = (self.values(&self.own(a))?, self.values(&self.own(b))?);
        Some(a.or(&b))
    }

    fn logical(&mut self, l: &'s LogicalExpression<'s>, exp: Option<&Ty>) -> C<Expr> {
        if l.operator != LogicalOperator::Coalesce {
            return self.logical_value(l, exp);
        }
        if matches!(unparen(&l.left), Expression::NullLiteral(_)) {
            return fail(l.span, "never-null", NULL_LEFT);
        }
        let hint = exp.map(|t| t.clone().or_null());
        let left = self.expr(&l.left, hint.as_ref())?;
        let null = left.ty == Ty::NullLit;
        let never = !null && !matches!(left.ty, Ty::Null(_));
        let first = self.own(&left).known.filter(|_| never);
        let left = peel(left);
        let Ty::Null(t) = left.ty.clone() else {
            let msg = match left.ty {
                Ty::NullLit => NULL_LEFT.to_owned(),
                _ => format!("{} is never null; `??` does nothing", self.name(&left.ty)),
            };
            return fail(l.span, "never-null", msg);
        };
        let right = match exp {
            Some(w) => self.expr_as(&l.right, w)?,
            None => self.arm(&l.right, &t)?,
        };
        let shown = Expr::new(Kind::Null, *t, left.span);
        let ty = match self.meet(&shown, &right)? {
            _ if null && right.ty == Ty::NullLit => {
                return fail(
                    l.span,
                    "null-with-a-type",
                    "this is always `null`: write a type or a value that can be there",
                );
            }
            ty => ty,
        };
        let left = if *t_of(&left) == ty {
            left
        } else {
            self.convert(left, &ty.clone().or_null())
        };
        let known = match first {
            Some(k) => Some(k),
            None if null => self.values(&self.own(&right)),
            None => self.known_either(&left, &right),
        };
        let right = self.convert(right, &ty);
        Ok(Expr::new(Kind::OrElse(Box::new([left, right])), ty, l.span).with(known))
    }

    fn not_null(&mut self, n: &'s TSNonNullExpression<'s>, exp: Option<&Ty>) -> C<Expr> {
        let x = self.expr(&n.expression, exp)?;
        match x.ty.clone() {
            Ty::Null(t) => {
                let known = x.known.clone();
                Ok(Expr::new(Kind::NotNull(Box::new(x)), *t, n.span).with(known))
            }
            Ty::NullLit => fail(
                n.span,
                "never-null",
                "this is `null` here, so `!` would always stop the program",
            ),
            _ => Ok(x),
        }
    }

    pub(crate) fn this_value(&mut self, span: Span) -> C<Expr> {
        match self.find_this(self.frames.len() - 1, span)? {
            Some(id) => Ok(Expr::new(Kind::Local(id), self.local_ty(id).clone(), span)),
            None => fail(
                span,
                "this-in-methods",
                "`this` is only allowed inside a class method or constructor",
            ),
        }
    }

    pub(crate) fn this_ready(&self, span: Span) -> C<()> {
        self.fr().this_ready(span)
    }

    fn object_shape(
        &self,
        o: &'s ObjectExpression<'s>,
        want: Option<&Ty>,
        from: Option<&Ty>,
    ) -> C<Shape> {
        let st = match (want, from) {
            (Some(Ty::Struct(i, _)), _) | (None, Some(Ty::Struct(i, _))) => Some(*i),
            _ => None,
        };
        if let Some(i) = st {
            let def = &self.t.structs[i];
            if def.cls.is_some() {
                let n = &def.name;
                return fail(
                    o.span,
                    "new-for-classes",
                    format!("{n} is a class: make it with `new {n}(...)`, not an object literal"),
                );
            }
            return Ok(Shape {
                fields: def.fields.clone(),
                ty: Ty::Struct(i, Ro::Mut),
                tag: None,
            });
        }
        match (want, from) {
            (Some(Ty::Union(..) | Ty::Variant(..) | Ty::Cases(..)) | None, Some(_)) => fail(
                o.span,
                "object-spread",
                "a spread copies an object of a named object type; a union value is written out with its `kind`",
            ),
            (Some(Ty::Union(u, _) | Ty::Variant(u, _, _) | Ty::Cases(u, _, _)), None) => {
                self.variant_shape(o, *u)
            }
            _ => fail(
                o.span,
                "named-object-types",
                "object literal needs a known type: annotate the variable or parameter",
            ),
        }
    }

    fn variant_shape(&self, o: &'s ObjectExpression<'s>, u: usize) -> C<Shape> {
        let def = &self.t.unions[u];
        let kind = o.properties.iter().find_map(|p| match p {
            ObjectPropertyKind::ObjectProperty(p) => match (&p.key, &p.value) {
                (PropertyKey::StaticIdentifier(k), Expression::StringLiteral(s))
                    if k.name.as_str() == "kind" =>
                {
                    Some(s.value.as_str().unwrap_or(""))
                }
                _ => None,
            },
            _ => None,
        });
        let Some(kind) = kind else {
            return fail(
                o.span,
                "kind-in-unions",
                format!("{} literal needs `kind: \"...\"`", def.name),
            );
        };
        let v = self.kind_index(u, kind, o.span)?;
        Ok(Shape {
            fields: def.variants[v].fields.clone(),
            ty: Ty::Variant(u, v, Ro::Mut),
            tag: Some(v),
        })
    }

    pub(crate) fn kind_index(&self, u: usize, kind: &str, span: Span) -> C<usize> {
        let def = &self.t.unions[u];
        match def.variants.iter().position(|x| x.kind == kind) {
            Some(v) => Ok(v),
            None => fail(
                span,
                "known-kind",
                format!("\"{kind}\" is not a kind of {}", def.name),
            ),
        }
    }

    fn object_from(&mut self, o: &'s ObjectExpression<'s>) -> C<Option<Expr>> {
        for p in o.properties.iter().skip(1) {
            if let ObjectPropertyKind::SpreadProperty(s) = p {
                return fail(
                    s.span,
                    "object-spread",
                    "a spread comes once, first in the literal: `{ ...o, x: 1 }`",
                );
            }
        }
        match o.properties.first() {
            Some(ObjectPropertyKind::SpreadProperty(s)) => self.expr(&s.argument, None).map(Some),
            _ => Ok(None),
        }
    }

    fn object(&mut self, o: &'s ObjectExpression<'s>, exp: Option<&Ty>) -> C<Expr> {
        let from = self.object_from(o)?;
        let Shape { fields, ty, tag } =
            self.object_shape(o, inner(exp), from.as_ref().map(|f| &f.ty))?;
        if let Some(f) = from.as_ref().filter(|f| f.ty.plain() != ty) {
            return fail(
                f.span,
                "object-spread",
                format!(
                    "expected {}, got {}: a spread copies an object of the same type",
                    self.name(&ty),
                    self.name(&f.ty)
                ),
            );
        }
        let mut out: Vec<(usize, Expr)> = vec![];
        for prop in &o.properties {
            let prop = match prop {
                ObjectPropertyKind::ObjectProperty(p) if !p.key.is_computed() => p,
                ObjectPropertyKind::SpreadProperty(_) => continue,
                p => return fail(p.span(), "known-syntax", "only `name: value` properties"),
            };
            let PropertyKey::StaticIdentifier(k) = &prop.key else {
                return fail(
                    prop.span,
                    "known-syntax",
                    "property names must be identifiers",
                );
            };
            let n = k.name.as_str();
            if n == "kind" && tag.is_some() {
                continue;
            }
            let Some(fi) = fields.iter().position(|(f, _)| f == n) else {
                return fail(
                    prop.span,
                    "known-field",
                    format!("{} has no field `{n}`", self.name(&ty)),
                );
            };
            if out.iter().any(|(i, _)| *i == fi) {
                return fail(prop.span, "one-definition", format!("`{n}` given twice"));
            }
            out.push((fi, self.expr_as(&prop.value, &fields[fi].1)?));
        }
        let given = |i: usize| out.iter().any(|(j, _)| *j == i);
        if from.is_none()
            && let Some(fi) = (0..fields.len()).find(|i| !given(*i))
        {
            return fail(
                o.span,
                "every-field",
                format!("missing field `{}`", fields[fi].0),
            );
        }
        let shared = from.as_ref().is_some_and(|f| f.ty.parts_readonly())
            && (0..fields.len()).any(|i| !given(i) && fields[i].1.deep() != fields[i].1);
        let ty = match ty {
            Ty::Struct(i, _) if shared => Ty::Struct(i, Ro::Parts),
            t => t,
        };
        let kind = Kind::Object {
            tag,
            from: from.map(Box::new),
            fields: out,
        };
        Ok(Expr::new(kind, ty, o.span))
    }

    fn array(&mut self, a: &'s ArrayExpression<'s>, exp: Option<&Ty>) -> C<Expr> {
        let mut early = None;
        let el = match inner(exp) {
            Some(t @ Ty::Array(..)) => Fact::element(t),
            _ => {
                let (el, x) = self.element_type(a)?;
                early = Some(x);
                Fact::bare(el)
            }
        };
        let named = early.is_none();
        let mut held = Held::default();
        let mut pieces = vec![];
        for item in &a.elements {
            let (e, spread) = match item {
                ArrayExpressionElement::SpreadElement(s) => (&s.argument, true),
                ArrayExpressionElement::Elision(x) => return hole(x.span),
                x => (x.to_expression(), false),
            };
            let done = early.take();
            if spread {
                let at = match done {
                    Some(x) => x,
                    None => self.expr(e, None)?,
                };
                let at = self.spread(a, e, at, &el.ty)?;
                held.add(self, Fact::element(&at.ty));
                pieces.push(Piece::Spread(at));
                continue;
            }
            let x = match done {
                Some(x) if self.t.assignable(&x.ty, &el.ty) => self.convert(x, &el.ty),
                _ => self.elem_as(e, &el)?,
            };
            held.add(self, self.exact(&el.ty, &x));
            pieces.push(Piece::One(x));
        }
        let ty = if named { el } else { held.all(self, el) }.list();
        Ok(Expr::new(Kind::Array(pieces), ty, a.span))
    }

    fn element_type(&mut self, a: &'s ArrayExpression<'s>) -> C<(Ty, Expr)> {
        let Some(first) = a.elements.first() else {
            return fail(
                a.span,
                "typed-empty-array",
                "empty array needs a type: `const a: f64[] = []`",
            );
        };
        let x = match first {
            ArrayExpressionElement::Elision(x) => return hole(x.span),
            ArrayExpressionElement::SpreadElement(s) => {
                let x = self.expr(&s.argument, None)?;
                return match &x.ty {
                    Ty::Array(t, ..) => Ok(((**t).clone(), x)),
                    t => fail(s.span, "object-spread", spreads_arrays(&self.name(t))),
                };
            }
            x => self.expr(x.to_expression(), None)?,
        };
        match &x.ty {
            Ty::NullLit => fail(
                a.span,
                "null-with-a-type",
                "`null` needs a type: `const xs: (T | null)[] = [null]`",
            ),
            Ty::Void => fail(x.span, "void-is-not-a-value", "void value"),
            t => Ok((t.clone().value(), x)),
        }
    }

    fn spread(
        &self,
        a: &'s ArrayExpression<'s>,
        e: &'s Expression<'s>,
        at: Expr,
        el: &Ty,
    ) -> C<Expr> {
        let Ty::Array(se, ..) = &at.ty else {
            return fail(
                e.span(),
                "object-spread",
                spreads_arrays(&self.name(&at.ty)),
            );
        };
        if !(se.plain() == el.plain() && self.t.assignable(se, el)) {
            self.shallow_copy(a, e, &at.ty, el, a.elements.len() == 1)?;
        }
        Ok(at)
    }

    fn template(&mut self, t: &'s TemplateLiteral<'s>) -> C<Expr> {
        let mut bits = vec![];
        for (i, q) in t.quasis.iter().enumerate() {
            let Some(cooked) = q.value.cooked.as_ref() else {
                return fail(
                    q.span,
                    "whole-characters",
                    "this template has an invalid escape",
                );
            };
            let Some(text) = cooked.as_str() else {
                return fail(
                    q.span,
                    "whole-characters",
                    "this template has a lone surrogate (`\\uD800`-`\\uDFFF` without its pair); write the whole character",
                );
            };
            if t.expressions.is_empty() {
                return self.string(Some(text), t.span);
            }
            if !text.is_empty() {
                bits.push(Bit::Text(text.to_owned()));
            }
            if let Some(e) = t.expressions.get(i) {
                bits.push(Bit::Value(self.printed(e)?));
            }
        }
        let known = self.constant_text(t);
        Ok(Expr::new(Kind::Template(bits), Ty::Str, t.span).with(known))
    }

    fn printed(&mut self, e: &'s Expression<'s>) -> C<Expr> {
        let x = self.expr(e, None)?;
        match &x.ty {
            Ty::Str | Ty::Lits(_) | Ty::Num(_) | Ty::Places | Ty::Dec | Ty::Bool => Ok(x),
            Ty::Never => Ok(self.convert(x, &Ty::Str)),
            Ty::Null(_) | Ty::NullLit => fail(
                e.span(),
                "template-not-null",
                format!(
                    "{} may be null, and a template does not print null: check `!== null` or use `??` first",
                    self.name(&x.ty)
                ),
            ),
            t => fail(
                e.span(),
                "template-scalars",
                format!(
                    "a template takes a string, a number, a decimal or a boolean, not {}: put a field of it in the template",
                    self.name(t)
                ),
            ),
        }
    }
}

fn t_of(x: &Expr) -> &Ty {
    match &x.ty {
        Ty::Null(t) => t,
        t => t,
    }
}

fn spreads_arrays(got: &str) -> String {
    format!("`...` spreads an array, not {got}")
}

fn hole<T>(span: Span) -> C<T> {
    fail(
        span,
        "known-syntax",
        "holes are not supported: write every element",
    )
}

fn refused<T>(e: &Expression<'_>) -> C<T> {
    let span = e.span();
    match e {
        Expression::TSAsExpression(_) => fail(span, "no-type-assertions", "`as` is not allowed"),
        Expression::TSTypeAssertion(_) => fail(
            span,
            "no-type-assertions",
            "type assertions are not allowed",
        ),
        Expression::FunctionExpression(_) => fail(
            span,
            "arrow-functions",
            "function expressions are not supported: write an arrow function, `(x: T) => ...`",
        ),
        Expression::AssignmentExpression(_) => fail(
            span,
            "assignment-is-a-statement",
            "assignment is a statement here",
        ),
        Expression::UpdateExpression(_) => fail(
            span,
            "assignment-is-a-statement",
            "++/-- is a statement here",
        ),
        _ => fail(span, "known-syntax", "expression not supported"),
    }
}

impl Frame<'_> {
    pub(crate) fn this_ready(&self, span: Span) -> C<()> {
        match self.flow.first_unset() {
            Some(name) => fail(
                span,
                "field-set-before-read",
                format!(
                    "`this` is used before `this.{name}` is set: assign `this.{name} = ...` first, or give the field a value where it is declared"
                ),
            ),
            None => Ok(()),
        }
    }
}
