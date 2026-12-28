use oxc_ast::ast::{
    ArrowFunctionExpression, Expression, Function, LogicalOperator, ReturnStatement,
};
use oxc_ast_visit::Visit;
use oxc_semantic::ScopeFlags;
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind, Piece, Stmt, StmtKind};
use crate::syntax::unparen;
use crate::types::{Nil, Ty};

use super::assign::after;
use super::flow::Fact;
use super::rest::Args;
use super::{C, Check};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Flat {
    One,
    OrNone,
}

#[derive(Default)]
struct Given(Vec<(Span, Flat)>);

impl Given {
    fn add(&mut self, e: &Expression<'_>, way: Flat) {
        match unparen(e) {
            Expression::ArrayExpression(_) | Expression::NullLiteral(_) => {}
            Expression::ConditionalExpression(c) => {
                self.add(&c.consequent, way);
                self.add(&c.alternate, way);
            }
            Expression::LogicalExpression(l) if l.operator == LogicalOperator::Coalesce => {
                self.add(&l.left, Flat::OrNone);
                self.add(&l.right, way);
            }
            e => self.0.push((e.span(), way)),
        }
    }
}

impl<'a> Visit<'a> for Given {
    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}

    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}

    fn visit_return_statement(&mut self, r: &ReturnStatement<'a>) {
        if let Some(e) = &r.argument {
            self.add(e, Flat::One);
        }
    }
}

fn taken_by_one(e: &Expression<'_>) -> bool {
    matches!(
        e,
        Expression::ObjectExpression(_)
            | Expression::StringLiteral(_)
            | Expression::NumericLiteral(_)
            | Expression::BooleanLiteral(_)
            | Expression::TemplateLiteral(_)
            | Expression::UnaryExpression(_)
            | Expression::BinaryExpression(_)
            | Expression::NewExpression(_)
            | Expression::ArrowFunctionExpression(_)
    )
}

impl<'s> Check<'s> {
    pub(crate) fn one_or_many(&mut self, args: &Args<'s>) {
        let Some(Expression::ArrowFunctionExpression(f)) = args.plain.first().map(|e| unparen(e))
        else {
            return;
        };
        if f.return_type.is_some() || f.r#async {
            return;
        }
        let mut given = Given::default();
        match f.body.as_expression() {
            Some(e) => given.add(e, Flat::One),
            None => given.visit_arrow_function_body(&f.body),
        }
        self.flats.extend(given.0);
    }

    pub(crate) fn flat_way(&self, e: &Expression<'_>) -> Option<Flat> {
        if self.flats.is_empty() {
            return None;
        }
        self.flats.get(&e.span()).copied()
    }

    pub(crate) fn flat_hint(e: &Expression<'_>, exp: Option<&Ty>) -> Option<Ty> {
        match exp.map(Ty::there) {
            Some(list @ Ty::Array(..)) if taken_by_one(e) => Some(Fact::element(list).ty),
            _ => exp.cloned(),
        }
    }

    pub(crate) fn as_list(&mut self, x: Expr, way: Flat, exp: Option<&Ty>) -> C<Expr> {
        let want = match exp.map(Ty::there) {
            Some(list @ Ty::Array(..)) if !self.t.open(list) => Some(Fact::element(list).ty),
            _ => None,
        };
        let many = |s: &Self, t: &Ty| {
            matches!(
                t,
                Ty::Array(..) | Ty::Param(_) | Ty::Unknown | Ty::Never | Ty::Void
            ) || *t == Ty::NullLit
                || s.t.tuple(t).is_some()
        };
        if self.t.tuple(&x.ty).is_some() {
            return self.tuple_as_list(x);
        }
        if many(self, x.ty.there()) {
            return Ok(x);
        }
        let parts = match x.ty.there() {
            mix @ Ty::Mix(..) => self.t.parts(mix),
            _ => vec![],
        };
        let some = parts.iter().any(|t| many(self, t));
        if way == Flat::One || !matches!(x.ty, Ty::Null(..)) {
            return if some {
                self.some_as_list(x, &parts)
            } else {
                self.list_of_one(x, want.as_ref())
            };
        }
        let (ty, span) = (x.ty.clone(), x.span);
        let id = self.new_local(ty.clone());
        let first = Stmt {
            kind: StmtKind::Let(id, x),
            span,
        };
        let whole = || Box::new(Expr::new(Kind::Local(id), ty.clone(), span));
        let there = Expr::new(Kind::Narrow(whole(), false), ty.there().clone(), span);
        let list = if some {
            self.some_as_list(there, &parts)?
        } else {
            self.list_of_one(there, want.as_ref())?
        };
        let maybe = list.ty.clone().or(Some(Nil::Null));
        let is = Expr::new(Kind::IsNull(whole(), true), Ty::Bool, span);
        let none = Expr::new(Kind::Null, maybe.clone(), span);
        let parts = [is, none, self.convert(list, &maybe)];
        let made = Expr::new(Kind::Pick(Box::new(parts)), maybe, span);
        Ok(after(vec![first], Some(made), span))
    }

    fn list_of_one(&self, x: Expr, want: Option<&Ty>) -> C<Expr> {
        let span = x.span;
        let x = match want {
            Some(t) => self.fit(x, t, span)?,
            None => {
                let ty = x.ty.clone().value();
                self.convert(x, &ty)
            }
        };
        let list = Ty::arr(x.ty.clone());
        Ok(Expr::new(Kind::Array(vec![Piece::One(x)]), list, span))
    }

    fn some_as_list(&mut self, x: Expr, parts: &[Ty]) -> C<Expr> {
        let (lists, ones): (Vec<&Ty>, Vec<&Ty>) =
            parts.iter().partition(|t| matches!(t, Ty::Array(..)));
        let ([list], false) = (&lists[..], matches!(x.ty, Ty::Null(..))) else {
            return Ok(x);
        };
        let one = match &ones[..] {
            [one] => (*one).clone(),
            _ => self.t.mixed(ones.into_iter().cloned().collect()),
        };
        let Some(all) = self.met_types(&Fact::element(list).ty, &one) else {
            return Ok(x);
        };
        let (ty, span) = (x.ty.clone(), x.span);
        let id = self.new_local(ty.clone());
        let first = Stmt {
            kind: StmtKind::Let(id, x),
            span,
        };
        let whole = || Box::new(Expr::new(Kind::Local(id), ty.clone(), span));
        let is = Expr::new(Kind::Is(whole(), (*list).clone()), Ty::Bool, span);
        let many = Expr::new(Kind::Narrow(whole(), false), (*list).clone(), span);
        let many = self.elements_as(many, &all);
        let one = Expr::new(Kind::Narrow(whole(), false), one, span);
        let one = self.list_of_one(one, Some(&all))?;
        let gives = many.ty.clone();
        let parts = [is, many, self.convert(one, &gives)];
        let made = Expr::new(Kind::Pick(Box::new(parts)), gives, span);
        Ok(after(vec![first], Some(made), span))
    }
}
