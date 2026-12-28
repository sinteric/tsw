use oxc_ast::ast::{
    ArrayExpression, ArrayExpressionElement, AssignmentTarget, ChainElement,
    ComputedMemberExpression, ConditionalExpression, Expression, IdentifierReference,
    LogicalExpression, LogicalOperator, TSNonNullExpression, TemplateLiteral, UnaryExpression,
    UnaryOperator,
};
use oxc_semantic::SymbolId;
use oxc_span::{GetSpan, Span};

use crate::ir::{Bit, Expr, Kind, Piece};
use crate::known::{Known, Value};
use crate::syntax::{flexible, float_lit, unparen};
use crate::types::{Nil, Ty};

use super::cond::Test;
use super::flow::{Fact, Path, Root};
use super::frozen::const_inner;
use super::generators::no_function_here;
use super::generic_local::generic_value;
use super::held::Held;
use super::infer::Code;
use super::members::nothing;
use super::regex::PATTERN;
use super::resolve::too_deep_msg;
use super::widen::{Origin, number_of};
use super::{C, Check, Fail, Frame, Name, Unset, Var, fail, fail_fix};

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
    let Kind::Narrow(inner, sure) = x.kind else {
        return x;
    };
    if !matches!(inner.ty, Ty::Null(..)) || matches!(x.ty, Ty::Null(..)) {
        let kind = Kind::Narrow(inner, sure);
        return Expr { kind, ..x };
    }
    let ty = match x.ty {
        Ty::Never | Ty::NullLit => inner.ty.clone(),
        ty => ty.or(inner.ty.nil()),
    };
    if ty == inner.ty {
        return Expr {
            known: x.known,
            ..*inner
        };
    }
    let kind = Kind::Narrow(inner, sure);
    Expr { kind, ty, ..x }
}

const NULL_LEFT: &str = "`null ??` always gives its right side: write that alone";

fn only_null(e: &Expression<'_>) -> bool {
    match unparen(e) {
        Expression::NullLiteral(_) => true,
        Expression::AssignmentExpression(a) => only_null(&a.right),
        _ => false,
    }
}

fn empty_list(e: &Expression<'_>) -> bool {
    matches!(unparen(e), Expression::ArrayExpression(a) if a.elements.is_empty())
}

impl<'s> Check<'s> {
    pub(crate) fn expr(&mut self, e: &'s Expression<'s>, exp: Option<&Ty>) -> C<Expr> {
        if let Some(way) = self.flat_way(e) {
            let hint = Self::flat_hint(e, exp);
            let x = self.one_expr(e, hint.as_ref())?;
            return self.as_list(x, way, exp);
        }
        self.one_expr(e, exp)
    }

    fn one_expr(&mut self, e: &'s Expression<'s>, exp: Option<&Ty>) -> C<Expr> {
        let x = self.expr_in(e, exp)?;
        let x = self.plain_flag(x);
        if x.ty.too_deep() {
            return fail(e.span(), "type-depth", too_deep_msg());
        }
        self.note_num(e.span(), &x.ty);
        Ok(self.as_widened(e.span(), x))
    }

    fn expr_in(&mut self, e: &'s Expression<'s>, exp: Option<&Ty>) -> C<Expr> {
        let exp = exp.filter(|t| takes_open(e) || !self.t.open(t));
        let part = match exp.map(Ty::there) {
            Some(mix @ Ty::Mix(..)) if !passes_on(e) => Some(self.part_meant(mix, e)),
            Some(want @ Ty::Unknown) => Some(self.meant_unknown(e, want)?),
            _ => None,
        };
        let exp = match &part {
            Some(part) => part.as_ref(),
            None => exp,
        };
        if let Some(Ty::Fn(k)) = exp.map(Ty::there)
            && let Some(x) = self.fn_value(e, *k)?
        {
            return Ok(x);
        }
        match e {
            Expression::ParenthesizedExpression(p) => match &p.expression {
                Expression::AssignmentExpression(a) => self.assign_value(a),
                e => self.expr(e, exp),
            },
            Expression::UpdateExpression(u) => self.update_value(u),
            Expression::AssignmentExpression(a) if self.sharing.chained.contains(&a.span.start) => {
                self.assign_value(a)
            }
            Expression::AssignmentExpression(a) => self.bare_assignment(a),
            Expression::NumericLiteral(n) => self.number(n, exp, false, n.span),
            Expression::BooleanLiteral(b) => {
                let known = Some(Known::one(Value::Bool(b.value)));
                Ok(Expr::new(Kind::Bool(b.value), Ty::Bool, b.span).with(known))
            }
            Expression::NullLiteral(n) => {
                let ty = match exp {
                    Some(t) if t.nil().is_some_and(|n| Nil::Null.fits(n)) => t.clone(),
                    _ => Ty::NullLit,
                };
                Ok(Expr::new(Kind::Null, ty, n.span))
            }
            Expression::StringLiteral(s) => self.text_lit(s, exp),
            Expression::RegExpLiteral(r) => self.regex(r),
            Expression::TemplateLiteral(t) => self.template(t),
            Expression::Identifier(id) => self.ident_value(id, exp),
            Expression::UnaryExpression(u) => self.unary(u, exp),
            Expression::BinaryExpression(b) => self.binary(b, exp),
            Expression::LogicalExpression(l) => self.logical(l, exp),
            Expression::ConditionalExpression(c) => self.ternary(c, exp),
            Expression::StaticMemberExpression(m) => self.static_member(m, exp),
            Expression::ComputedMemberExpression(c) => self.index_get(c),
            Expression::CallExpression(c) => self.call(c, exp),
            Expression::ObjectExpression(o) => self.object(o, exp),
            Expression::ArrayExpression(a) => self.array(a, exp),
            Expression::NewExpression(x) => self.new_expr(x, exp),
            Expression::ThisExpression(x) => {
                self.this_ready(x.span)?;
                self.this_value(x.span)
            }
            Expression::ArrowFunctionExpression(x) => {
                self.untyped_value(Code::Arrow(x, None), None)
            }
            Expression::AwaitExpression(a) => self.awaited(a),
            Expression::YieldExpression(y) => self.yields_alone(y),
            Expression::ChainExpression(ch) => self.optional_chain(ch, exp),
            Expression::TSNonNullExpression(x) => self.not_null(x, exp),
            Expression::TSAsExpression(a) => self.assertion(a, exp),
            Expression::TSSatisfiesExpression(s) => self.satisfies(s),
            Expression::TSTypeAssertion(a) => self.old_assertion(a),
            other => refused(other),
        }
    }

    pub(crate) fn local_ty(&self, id: usize) -> &Ty {
        &self.fr().locals[id].ty
    }

    pub(crate) fn lookup(&mut self, id: &IdentifierReference<'s>) -> C<Option<Name>> {
        let found = self.named(id)?;
        match &found {
            Some(Name::Var(v)) => self.has_value(v, id)?,
            None if self.fns_known => {
                self.const_named(&id.name, id.span)?;
            }
            _ => {}
        }
        Ok(found)
    }

    pub(crate) fn has_value(&self, v: &Var, id: &IdentifierReference<'s>) -> C<()> {
        match v.unset {
            Some(unset) if !self.fr().flow.is_filled(v.id) => read_early(&id.name, id.span, unset),
            _ => Ok(()),
        }
    }

    pub(crate) fn named(&mut self, id: &IdentifierReference<'s>) -> C<Option<Name>> {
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
        let above = self.scoping.symbol_span(sym).end <= id.span.start;
        let why = if above || self.scoping.symbol_flags(sym).is_function() {
            format!("`{n}` uses values that are declared below this line: call it after them")
        } else {
            format!("`{n}` is declared below this line: move its declaration up")
        };
        fail(id.span, "known-name", why)
    }

    pub(crate) fn const_at(&self, name: &str) -> Option<usize> {
        if self.gcx.get(name).is_some() {
            return None;
        }
        self.const_names.get(name).copied()
    }

    pub(crate) fn path_of(&mut self, e: &'s Expression<'s>) -> C<Option<Path<'s>>> {
        Ok(match unparen(e) {
            Expression::Identifier(id) => match self.lookup(id)? {
                Some(Name::Var(v)) => Some(Path {
                    root: Root::Local(v.id),
                    names: vec![],
                }),
                Some(_) => None,
                None => self.const_at(id.name.as_str()).map(|k| Path {
                    root: Root::Const(k),
                    names: vec![],
                }),
            },
            Expression::ThisExpression(_) => self.fr().this.map(|id| Path {
                root: Root::Local(id),
                names: vec![],
            }),
            Expression::TSNonNullExpression(x) => self.path_of(&x.expression)?,
            Expression::StaticMemberExpression(m) => self.path_of_member(m)?,
            Expression::ChainExpression(ch) => match &ch.expression {
                ChainElement::StaticMemberExpression(m) => self.path_of_member(m)?,
                ChainElement::ComputedMemberExpression(c) => self.path_of_index(c)?,
                ChainElement::TSNonNullExpression(x) => self.path_of(&x.expression)?,
                _ => None,
            },
            Expression::ComputedMemberExpression(c) => self.path_of_index(c)?,
            Expression::AssignmentExpression(a) => match &a.left {
                AssignmentTarget::AssignmentTargetIdentifier(id) => {
                    let v = self.changeable(id)?;
                    Some(Path {
                        root: Root::Local(v.id),
                        names: vec![],
                    })
                }
                AssignmentTarget::StaticMemberExpression(m) => self.path_of_member(m)?,
                AssignmentTarget::ComputedMemberExpression(c) => self.path_of_index(c)?,
                _ => None,
            },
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
        if self.getters.contains(&c.span) {
            return Ok(None);
        }
        Ok(self.path_of(&c.object)?.map(|mut p| {
            p.names.push(name);
            p
        }))
    }

    fn index_name(&mut self, c: &'s ComputedMemberExpression<'s>) -> C<Option<&'s str>> {
        let name = match unparen(&c.expression) {
            Expression::NumericLiteral(n) => n.value.to_string(),
            Expression::StringLiteral(s) => match s.value.as_str() {
                Some(s) => s.to_owned(),
                None => return Ok(None),
            },
            Expression::Identifier(id) => match self.lookup(id)? {
                Some(Name::Var(v)) if !v.mutable => format!("#{}", v.id),
                _ => return Ok(None),
            },
            _ => return Ok(None),
        };
        Ok(Some(self.alloc.alloc_str(&name)))
    }

    pub(crate) fn narrowed(&self, p: &Path<'s>, x: Expr, check: bool) -> Expr {
        match self.fr().flow.get(p) {
            Some(f) => self.seen_as(x, f, check || self.fr().flow.is_told(p.root)),
            None => x,
        }
    }

    pub(crate) fn seen_as(&self, x: Expr, f: &Fact, check: bool) -> Expr {
        let known = f.known.clone().or_else(|| x.known.clone());
        let known = known.map(|k| Known {
            sure: k.sure && !check,
            ..k
        });
        let ty = self.t.part_of(&x.ty, f.ty.clone());
        if ty == x.ty {
            return x.with(known);
        }
        let (span, loose) = (x.span, x.loose);
        let x = Expr::new(Kind::Narrow(Box::new(x), check), ty, span).with(known);
        Expr { loose, ..x }
    }

    pub(crate) fn var_value(&self, v: &Var, span: Span) -> Expr {
        let l = &self.fr().locals[v.id];
        let x = Expr {
            loose: v.loose,
            ..Expr::new(Kind::Local(v.id), l.ty.clone(), span).with(v.known.clone())
        };
        let p = Path {
            root: Root::Local(v.id),
            names: vec![],
        };
        self.narrowed(&p, x, l.cell)
    }

    fn ident_value(&mut self, id: &'s IdentifierReference<'s>, exp: Option<&Ty>) -> C<Expr> {
        let n = id.name.as_str();
        if n == "undefined" {
            let missing = exp.is_some_and(|t| t.nil() == Some(Nil::Missing));
            if missing {
                return fail(
                    id.span,
                    "no-undefined",
                    "`undefined` is not written: leave the value out, or give it a type with `| null` and use `null`",
                );
            }
            return fail_fix(
                id.span,
                "no-undefined",
                "`undefined` does not exist here: use `null`",
                Some((id.span, "null".to_owned())),
            );
        }
        self.no_local_rest(id)?;
        match self.lookup(id)? {
            Some(Name::Bad) => return Err(Fail::Told),
            Some(Name::Lam(k)) => return self.local_fn_value(k, id.span),
            Some(Name::Gen(_)) => return generic_value(n, id.span),
            Some(Name::Var(v)) => {
                self.assumed_there.extend(v.read.map(|_| id.span));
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
        if let Some(k) = self.const_at(n) {
            let x = self.const_use(k, exp, id.span)?;
            let p = Path {
                root: Root::Const(k),
                names: vec![],
            };
            return Ok(self.narrowed(&p, x, false));
        }
        if self.named_target(n).is_none()
            && let Some(x) = self.named_number(n, exp, id.span)
        {
            return Ok(x);
        }
        self.own_value(n, id.span)
    }

    fn unary(&mut self, u: &'s UnaryExpression<'s>, exp: Option<&Ty>) -> C<Expr> {
        match u.operator {
            UnaryOperator::UnaryNegation => {
                if let Expression::NumericLiteral(n) = unparen(&u.argument) {
                    return self.number(n, exp, true, u.span);
                }
                let x = self.expr(&u.argument, exp)?;
                let x = self.apparent(x);
                match &x.ty {
                    Ty::Param(_) => return self.no_sum(&x.ty, u.span),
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
                    Ty::Mix(..) => return self.one_part_first(&x.ty, u.argument.span()),
                    Ty::Null(..) => return self.null_operand(&x.ty, u.argument.span()),
                    t => {
                        return fail(
                            u.span,
                            "known-operator",
                            format!("cannot negate {}", self.name(t)),
                        );
                    }
                }
                let (ty, loose) = (x.ty.clone(), self.loose(&u.argument, &x));
                Ok(Expr {
                    loose,
                    ..Expr::new(Kind::Neg(Box::new(x)), ty, u.span)
                })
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
                if self.loose(&u.argument, &x) {
                    return self.loose_bits("~", &u.argument, self.named_origin(&u.argument));
                }
                let ty = x.ty.clone();
                Ok(Expr::new(Kind::Flip(Box::new(x)), ty, u.span))
            }
            UnaryOperator::Typeof => self.typeof_value(u),
            UnaryOperator::UnaryPlus => self.no_plus(u),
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
        let lits = match t.there() {
            Ty::Mix(all) => all.iter().find_map(Ty::plain_lits),
            _ => t.plain_lits(),
        };
        let hint = match (lits, unparen(e)) {
            (Some(set), Expression::StringLiteral(s)) => {
                let known = s
                    .value
                    .as_str()
                    .is_some_and(|v| self.t.lit_index(set, v).is_some());
                known.then_some(t)
            }
            (Some(_), _) if t.plain_lits().is_some() => None,
            (_, Expression::ObjectExpression(_)) if self.t.holds_literals(t) => None,
            (_, Expression::LogicalExpression(_)) => None,
            _ if *t == Ty::NullLit => None,
            _ => Some(t),
        };
        let mut x = self.expr(e, hint)?;
        if matches!(x.kind, Kind::Null) {
            x.ty = Ty::NullLit;
        }
        Ok(x)
    }

    pub(crate) fn arm_with(
        &mut self,
        e: &'s Expression<'s>,
        t: &Ty,
        before: &[Origin<'s>],
    ) -> C<Expr> {
        let done = self.arm(e, t);
        let own = done.as_ref().ok().map(|x| x.ty.clone().value());
        if own.is_some_and(|own| self.met_types(t, &own).is_some()) {
            return done;
        }
        let own = match &done {
            Ok(x) => Some(x.ty.clone()),
            Err(_) => self.tried(|s| s.expr(e, None).map(|x| x.ty)),
        };
        let Some(own) = own else {
            return done;
        };
        let from = self.written_at(e);
        if self.widen_all(&from, &own, t) | self.widen_all(before, t, &own) {
            return Ok(self.assumed(t, e.span()));
        }
        done
    }

    pub(crate) fn both_types(&self, x: &Ty, y: &Ty) -> Option<Ty> {
        self.one_kind(x, y).or_else(|| {
            let both = |a: &Ty, b: &Ty| self.one_kind(a, b);
            let met = self.t.kinds_met(x.there(), y.there(), &both)?;
            Some(met.or(x.nil()).or(y.nil()))
        })
    }

    pub(crate) fn one_kind(&self, x: &Ty, y: &Ty) -> Option<Ty> {
        let text = Ty::Str;
        let fit = |t: &Ty| self.t.assignable(x, t) && self.t.assignable(y, t);
        Some(match (x, y) {
            (Ty::NullLit, y) => y.clone().or_null(),
            (x, Ty::NullLit) => x.clone().or_null(),
            (x, y) if self.t.assignable(y, x) => x.clone(),
            (x, y) if self.t.assignable(x, y) => y.clone(),
            _ if fit(&text) => text,
            (x, y) if x.nil().is_some() || y.nil().is_some() => {
                let there = self.one_kind(x.there(), y.there())?;
                there.or(x.nil()).or(y.nil())
            }
            _ => return None,
        })
    }

    pub(crate) fn met_types(&mut self, x: &Ty, y: &Ty) -> Option<Ty> {
        self.both_types(x, y)
            .or_else(|| self.one_type_of_parts(&[Fact::bare(x.clone()), Fact::bare(y.clone())]))
    }

    pub(crate) fn meet(&mut self, a: &Expr, b: &Expr) -> C<Ty> {
        let (x, y) = (a.ty.clone().value(), b.ty.clone().value());
        if let Some(t) = self.met_types(&x, &y) {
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
        let a = self.near(&c.consequent, want)?;
        let after = std::mem::replace(&mut self.f().flow, no);
        let b = self.near(&c.alternate, want)?;
        self.join_flow(after);
        let known = self.known_either(&a, &b);
        let ty = if a.ty == *want && b.ty == *want {
            want.clone()
        } else {
            self.meet(&a, &b)?
        };
        let (a, b) = (self.convert(a, &ty), self.convert(b, &ty));
        let kind = Kind::Pick(Box::new([test, a, b]));
        Ok(Expr::new(kind, ty, c.span).with(known))
    }

    fn near(&mut self, e: &'s Expression<'s>, want: &Ty) -> C<Expr> {
        if self.never_runs() {
            return Ok(Self::never_here(e.span()));
        }
        if number_of(want).is_none() {
            return self.expr_as(e, want);
        }
        let x = self.expr(e, Some(want))?;
        if x.ty.clone().value() == Ty::F64 || x.ty == Ty::F64.or_null() {
            return Ok(x);
        }
        self.fit(x, want, e.span())
    }

    fn either(&mut self, c: &'s ConditionalExpression<'s>, hint: Option<&Ty>) -> C<Expr> {
        let Test { x: test, yes, no } = self.cond(&c.test)?;
        let later = |e: &Expression<'_>| empty_list(e) || flexible(self.src, e);
        let swap = later(&c.consequent) && !later(&c.alternate);
        let ((first, f1), (second, f2)) = if swap {
            ((&c.alternate, no), (&c.consequent, yes))
        } else {
            ((&c.consequent, yes), (&c.alternate, no))
        };
        self.f().flow = f1;
        let x = if self.never_runs() {
            Self::never_here(first.span())
        } else {
            self.arm(first, hint.unwrap_or(&Ty::NullLit))?
        };
        let after = std::mem::replace(&mut self.f().flow, f2);
        let near = match (hint, &x.ty) {
            (hint, Ty::Never) => hint.cloned().unwrap_or(Ty::NullLit),
            (Some(t), Ty::NullLit) => t.clone(),
            _ if self.loose(first, &x) && hint.is_none() => Ty::NullLit,
            (_, t) => t.clone().value(),
        };
        let y = if self.never_runs() {
            Self::never_here(second.span())
        } else {
            let from = self.written_at(first);
            self.arm_with(second, &near, &from)?
        };
        self.join_flow(after);
        let known = self.known_either(&x, &y);
        let loose = self.loose(first, &x) && self.loose(second, &y);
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
        let x = Expr::new(Kind::Pick(Box::new([test, a, b])), ty, c.span).with(known);
        Ok(Expr { loose, ..x })
    }

    fn known_either(&self, a: &Expr, b: &Expr) -> Option<Known> {
        let (a, b) = (self.values(&self.own(a))?, self.values(&self.own(b))?);
        Some(a.or(&b))
    }

    fn logical(&mut self, l: &'s LogicalExpression<'s>, exp: Option<&Ty>) -> C<Expr> {
        if l.operator != LogicalOperator::Coalesce {
            return self.logical_value(l, exp);
        }
        if only_null(&l.left) {
            return fail(l.span, "never-null", NULL_LEFT);
        }
        let hint = exp.map(|t| t.clone().or(Some(Nil::Either)));
        let left = self.expr(&l.left, hint.as_ref())?;
        let left = self.holding(left);
        let null = left.ty == Ty::NullLit;
        let never = !null && !matches!(left.ty, Ty::Null(..));
        let first = self.own(&left).known.filter(|_| never);
        let left = match unparen(&l.right) {
            Expression::ArrayExpression(_) => self.texts_or_none(peel(left)),
            _ => peel(left),
        };
        let Ty::Null(t, _) = left.ty.clone() else {
            let msg = match left.ty {
                Ty::NullLit => NULL_LEFT.to_owned(),
                _ => format!("{} is never null; `??` does nothing", self.name(&left.ty)),
            };
            return fail(l.span, "never-null", msg);
        };
        if empty_list(&l.right) {
            self.empty_of(&t, l.right.span())?;
        }
        let right = match exp {
            Some(w) => self.near(&l.right, w)?,
            None => self.arm_with(&l.right, &t, &self.written_at(&l.left))?,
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
        let left = if *left.ty.there() == ty {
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

    fn empty_of(&self, t: &Ty, span: Span) -> C<()> {
        let family = self.t.own(t).map(|own| own.family());
        let Some(kind @ ("Map" | "Set")) = family else {
            return Ok(());
        };
        fail_fix(
            span,
            "typed-empty-array",
            format!(
                "`[]` is a list, and this is {}: an empty one is `new {kind}()`",
                self.name(t)
            ),
            Some((span, format!("new {kind}()"))),
        )
    }

    fn not_null(&mut self, n: &'s TSNonNullExpression<'s>, exp: Option<&Ty>) -> C<Expr> {
        let x = self.expr(&n.expression, exp)?;
        self.asserted(x, n.span)
    }

    pub(crate) fn asserted(&self, x: Expr, span: Span) -> C<Expr> {
        let x = self.holding(x);
        match x.ty.clone() {
            Ty::Null(t, _) => {
                let (known, loose) = (x.known.clone(), x.loose);
                let x = Expr::new(Kind::NotNull(Box::new(x)), *t, span).with(known);
                Ok(Expr { loose, ..x })
            }
            Ty::NullLit => fail(
                span,
                "never-null",
                "this is `null` here, so `!` would always stop the program",
            ),
            _ => Ok(x),
        }
    }

    pub(crate) fn this_value(&mut self, span: Span) -> C<Expr> {
        self.after_super(span)?;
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

    pub(crate) fn array(&mut self, a: &'s ArrayExpression<'s>, exp: Option<&Ty>) -> C<Expr> {
        if let Some(want) = exp.map(Ty::there) {
            if let Some((st, ro)) = self.t.tuple(want) {
                return self.tuple(a, (st, ro));
            }
            if matches!(want, Ty::Array(..)) && self.t.open(want) {
                return self.open_list(a, want);
            }
        }
        if exp.is_none()
            && let Some(el) = self.told_by_another(a)
        {
            return self.array(a, Some(&Ty::arr(el)));
        }
        let mut early = None;
        let el = match exp.map(Ty::there) {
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
                let walked = !matches!(at.ty, Ty::Array(..));
                let at = self.listed(at)?;
                let at = self.spread(a, (e, walked), at, &el.ty)?;
                held.add(self, Fact::element(&at.ty));
                pieces.push(Piece::Spread(at));
                continue;
            }
            let x = match done {
                Some(x) if self.t.assignable(&x.ty, &el.ty) => self.convert(x, &el.ty),
                _ if !named && self.is_new_kind(e, &el.ty) => {
                    let x = self.expr(e, None)?;
                    self.fit(x, &el.ty, e.span())?
                }
                _ if !named => match self.element_or_wider(a, e, &el) {
                    Ok(x) => x,
                    Err(f) => match self.elements_joined(a, e, &el.ty) {
                        Some(t) => return self.array(a, Some(&Ty::arr(t))),
                        None => return Err(self.other_kind(e, &el.ty, f)),
                    },
                },
                _ => self.elem_as(e, &el)?,
            };
            held.add(self, self.exact(&el.ty, &x));
            pieces.push(Piece::One(x));
        }
        let ty = if named { el } else { held.all(self, el) }.list();
        Ok(Expr::new(Kind::Array(pieces), ty, a.span))
    }

    fn element_or_wider(
        &mut self,
        a: &'s ArrayExpression<'s>,
        e: &'s Expression<'s>,
        el: &Fact,
    ) -> C<Expr> {
        let done = self.elem_as(e, el);
        if done.is_ok() {
            return done;
        }
        let own = self.tried(|s| s.expr(e, None).map(|x| x.ty));
        let Some(own) = own else { return done };
        let from = self.written_at(e);
        if self.widen_before(a, e, &el.ty, &own) | self.widen_all(&from, &own, &el.ty) {
            return Ok(self.assumed(&el.ty, e.span()));
        }
        done
    }

    fn elements_joined(
        &mut self,
        a: &'s ArrayExpression<'s>,
        from: &'s Expression<'s>,
        el: &Ty,
    ) -> Option<Ty> {
        let mut all = el.clone();
        let items = a.elements.iter().filter_map(|x| x.as_expression());
        for e in items.skip_while(|e| e.span() != from.span()) {
            let own = self.tried(|s| s.expr(e, None).map(|x| x.ty.value()));
            let met = own.as_ref().and_then(|own| self.met_types(&all, own));
            match (met, own) {
                (Some(met), _) => all = met,
                (None, _) if all == *el => return None,
                (None, Some(own)) => {
                    let from = self.written_at(e);
                    self.widen_all(&from, &own, &all);
                    self.widen_before(a, e, &all, &own);
                }
                (None, None) => {}
            }
        }
        Some(all).filter(|t| t != el)
    }

    fn widen_before(
        &mut self,
        a: &'s ArrayExpression<'s>,
        e: &'s Expression<'s>,
        have: &Ty,
        need: &Ty,
    ) -> bool {
        let mut widened = false;
        for item in &a.elements {
            let from = match item {
                ArrayExpressionElement::SpreadElement(s) => {
                    vec![Origin::of(&s.argument).element()]
                }
                ArrayExpressionElement::Elision(_) => continue,
                x if x.span() == e.span() => break,
                x => self.written_at(x.to_expression()),
            };
            widened |= self.widen_all(&from, have, need);
        }
        widened
    }

    fn is_new_kind(&self, e: &Expression<'_>, el: &Ty) -> bool {
        matches!(unparen(e), Expression::ObjectExpression(_)) && self.t.holds_literals(el)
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
                let x = self.spread_list(x)?;
                return Ok((Fact::element(&x.ty).ty, x));
            }
            x => {
                let x = x.to_expression();
                let mut all = a
                    .elements
                    .iter()
                    .filter_map(ArrayExpressionElement::as_expression);
                let number = flexible(self.src, x) && all.any(|e| float_lit(self.src, e));
                self.expr(x, number.then_some(&Ty::F64))?
            }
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
        &mut self,
        a: &'s ArrayExpression<'s>,
        (e, walked): (&'s Expression<'s>, bool),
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
        if !self.t.assignable(se, el) {
            let se = (**se).clone();
            if self.widen_before(a, e, el, &se) {
                return Ok(self.assumed(&Ty::arr(el.clone()), e.span()));
            }
            self.shallow_copy(a, (e, walked), &at.ty, el)?;
        }
        Ok(self.elements_as(at, el))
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

    pub(crate) fn printed(&mut self, e: &'s Expression<'s>) -> C<Expr> {
        let x = self.expr(e, None)?;
        self.as_text(x, e.span())
    }

    pub(crate) fn as_text(&mut self, x: Expr, at: Span) -> C<Expr> {
        let any = matches!(x.ty, Ty::Param(_));
        let x = self.apparent(x);
        match &x.ty {
            t if self.t.written(t) => Ok(x),
            Ty::Param(p) if self.t.is_keys(*p) => fail(
                at,
                super::rigid::RULE,
                format!(
                    "{} may be a symbol in TypeScript: write `String(...)` around it",
                    self.name(&x.ty)
                ),
            ),
            Ty::Param(_) => Ok(x),
            Ty::Mix(..) if any => Ok(x),
            t if self.holds_unknown(t) => Ok(self.unknown_text(x)),
            Ty::Mix(..) => self.mixed_text(x, at),
            Ty::Never => Ok(self.convert(x, &Ty::Str)),
            t if self.dated(t).is_some() || self.patterned(t) == Some(PATTERN) => self.own_text(x),
            Ty::Null(..) | Ty::NullLit => {
                let msg = format!(
                    "{} may be {}, and only what is there can be written as text: {}, or use `??`",
                    self.name(&x.ty),
                    nothing(&x.ty),
                    self.how_to_check(&x.ty, x.span)
                );
                self.fail_marked((at, "template-not-null"), &msg, at)
            }
            _ => self.object_text(x, at),
        }
    }
}

fn passes_on(e: &Expression<'_>) -> bool {
    matches!(
        e,
        Expression::ParenthesizedExpression(_)
            | Expression::ConditionalExpression(_)
            | Expression::LogicalExpression(_)
            | Expression::AwaitExpression(_)
            | Expression::CallExpression(_)
            | Expression::NullLiteral(_)
            | Expression::TSNonNullExpression(_)
    )
}

fn takes_open(e: &Expression<'_>) -> bool {
    if let Expression::TSAsExpression(a) = e {
        return const_inner(a).is_some();
    }
    matches!(
        e,
        Expression::ParenthesizedExpression(_)
            | Expression::ArrayExpression(_)
            | Expression::ConditionalExpression(_)
            | Expression::CallExpression(_)
            | Expression::NewExpression(_)
    )
}

pub(crate) fn spreads_arrays(got: &str) -> String {
    format!("`...` spreads an array or a string, not {got}")
}

pub(crate) fn hole<T>(span: Span) -> C<T> {
    fail(
        span,
        "known-syntax",
        "holes are not supported: write every element",
    )
}

fn refused<T>(e: &Expression<'_>) -> C<T> {
    let span = e.span();
    match e {
        Expression::FunctionExpression(f) => no_function_here(
            f,
            "function expressions are not supported: write an arrow function, `(x: T) => ...`",
        ),
        _ => fail(span, "known-syntax", "expression not supported"),
    }
}

pub(crate) fn read_early<T>(name: &str, span: Span, unset: Unset) -> C<T> {
    let null = |at: u32| (Span::empty(at), " = null".to_owned());
    fail_fix(
        span,
        "set-before-read",
        format!(
            "`{name}` may be read here before it has a value: set it on every way that leads here, or give it a value where it is declared"
        ),
        unset.null_goes.map(null),
    )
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
