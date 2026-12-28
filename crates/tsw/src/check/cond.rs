use oxc_ast::ast::{
    BinaryOperator, Expression, LogicalExpression, LogicalOperator, UnaryExpression, UnaryOperator,
};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Held, Kind, Short};
use crate::known::{Known, Value};
use crate::syntax::unparen;
use crate::types::{Nil, Ty};

use super::chain::is_eq;
use super::flow::{Fact, Flow, Path, owner};
use super::members::not_null;
use super::unclear::Ask;
use super::{C, Check, fail, fail_fix};

pub(crate) struct Test {
    pub(crate) x: Expr,
    pub(crate) yes: Flow,
    pub(crate) no: Flow,
}

impl Test {
    fn value(self) -> Test {
        match self.x.kind {
            Kind::Truthy(x) => Test { x: *x, ..self },
            _ => self,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Use {
    Test,
    Value,
}

fn literal(e: &Expression<'_>) -> bool {
    match unparen(e) {
        Expression::NumericLiteral(_)
        | Expression::StringLiteral(_)
        | Expression::NullLiteral(_)
        | Expression::ObjectExpression(_)
        | Expression::ArrayExpression(_) => true,
        Expression::TemplateLiteral(t) => t.expressions.is_empty(),
        Expression::ConditionalExpression(c) => literal(&c.consequent) && literal(&c.alternate),
        _ => false,
    }
}

impl<'s> Check<'s> {
    pub(crate) fn cond(&mut self, e: &'s Expression<'s>) -> C<Test> {
        self.cond_ask(e, Some(Ask::There(e)))
    }

    pub(crate) fn cond_ask(&mut self, e: &'s Expression<'s>, ask: Option<Ask<'s>>) -> C<Test> {
        let start = self.fr().flow.clone();
        let r = self.cond_in(e, ask);
        if r.is_err() {
            let after = self.take_flow();
            self.f().flow = start.with_filled(&after);
        }
        r
    }

    fn cond_in(&mut self, e: &'s Expression<'s>, ask: Option<Ask<'s>>) -> C<Test> {
        if let Expression::AssignmentExpression(a) = e {
            return self.assigned_test(a);
        }
        match unparen(e) {
            Expression::LogicalExpression(l) if l.operator != LogicalOperator::Coalesce => {
                return self.logic(l, None, Use::Test);
            }
            Expression::UnaryExpression(u) if u.operator == UnaryOperator::LogicalNot => {
                return self.not_test(u);
            }
            Expression::BinaryExpression(b) if is_eq(b.operator) => return self.eq_test(b),
            Expression::BinaryExpression(b) if b.operator == BinaryOperator::Instanceof => {
                return self.instance_test(b);
            }
            Expression::BinaryExpression(b) if b.operator == BinaryOperator::In => {
                return self.field_test(b);
            }
            Expression::CallExpression(c) if self.is_list_test(c)? => return self.list_test(c),
            Expression::BooleanLiteral(b) => {
                let x = Expr::new(Kind::Bool(b.value), Ty::Bool, b.span);
                let x = x.with(Some(Known::one(Value::Bool(b.value))));
                let flow = self.fr().flow.clone();
                let (yes, no) = if b.value {
                    (flow, Flow::dead())
                } else {
                    (Flow::dead(), flow)
                };
                return Ok(Test { x, yes, no });
            }
            other if literal(other) => {
                return fail(
                    e.span(),
                    "boolean-conditions",
                    "this condition is a literal, so it is always the same: test a value that can change",
                );
            }
            _ => {}
        }
        let x = self.expr(e, None)?;
        let x = self.testable(x);
        self.can_test(&x.ty, e.span())?;
        if let Some(ask) = ask {
            let clear = self.clear_test(&x, ask);
            self.told(clear);
        }
        self.truth(e, x)
    }

    pub(crate) fn tested(&mut self, e: &'s Expression<'s>) -> C<Expr> {
        let Test { x, yes, no } = self.cond(e)?;
        self.f().flow = self.join(yes, no);
        Ok(x)
    }

    pub(crate) fn can_test(&self, t: &Ty, span: Span) -> C<()> {
        let inner = match t {
            Ty::Null(t, _) => &**t,
            t => t,
        };
        let name = self.name(t);
        match inner {
            Ty::Bool | Ty::Str | Ty::Num(_) | Ty::Lits(_) | Ty::NullLit | Ty::Never => Ok(()),
            Ty::Param(_) => Ok(()),
            Ty::Dec => fail(
                span,
                "boolean-conditions",
                format!(
                    "{name} is not a condition, because a decimal is true even when it is 0: compare it, `x.eq(decimal(\"0\"))`, or test it with `{}`",
                    not_null(t)
                ),
            ),
            Ty::Void => fail(
                span,
                "boolean-conditions",
                "condition must be a value, and this is void",
            ),
            _ if matches!(t, Ty::Null(..)) && !matches!(inner, Ty::Mix(..)) => Ok(()),
            Ty::Mix(..) => self.one_part_first(t, span),
            _ => fail(
                span,
                "never-null",
                format!("{name} is never null, so this test is always true"),
            ),
        }
    }

    fn truth(&mut self, e: &'s Expression<'s>, x: Expr) -> C<Test> {
        let path = self.path_of(e)?;
        let mut t = self.truth_at(path.as_ref(), Some(e), x);
        self.learn_guard(e, &t.x, (&mut t.yes, &mut t.no))?;
        Ok(t)
    }

    pub(crate) fn truth_at(
        &self,
        path: Option<&Path<'s>>,
        e: Option<&'s Expression<'s>>,
        x: Expr,
    ) -> Test {
        let whole = Fact::there(&x);
        let (is, not) = (self.when(&whole, true), self.when(&whole, false));
        let (mut yes, mut no) = (self.fr().flow.clone(), self.fr().flow.clone());
        if let Some(e) = e {
            self.learn_chain(&mut yes, e);
        }
        if let Some(p) = path {
            let on = owner(&x);
            if is != whole {
                self.learn_part(&mut yes, p, on.as_ref(), is);
            }
            if not != whole && e.and_then(|e| self.cut_chain(e)).is_none() {
                self.learn_part(&mut no, p, on.as_ref(), not);
            }
        }
        let x = match x.ty {
            Ty::Bool => x,
            _ => {
                let span = x.span;
                Expr::new(Kind::Truthy(Box::new(x)), Ty::Bool, span)
            }
        };
        Test { x, yes, no }
    }

    pub(crate) fn when(&self, f: &Fact, truthy: bool) -> Fact {
        let rest = Fact::bare(match f.ty.nil() {
            Some(Nil::Null) => Ty::NullLit,
            Some(_) => f.ty.clone(),
            None => Ty::Never,
        });
        let plain = f.clone().not_null();
        let known = self
            .values(&plain)
            .map(|k| k.only(|v| v.truthy() == truthy));
        let known = known.filter(|k| !self.every_value(&plain.ty, k));
        match plain.ty {
            Ty::Never if truthy => plain,
            Ty::Never => rest,
            ty if truthy => Fact::new(ty, known),
            Ty::Bool | Ty::Str | Ty::Num(_) | Ty::Lits(_) | Ty::Param(_) => {
                Fact::new(f.ty.clone(), known)
            }
            _ => rest,
        }
    }

    pub(crate) fn not_test(&mut self, u: &'s UnaryExpression<'s>) -> C<Test> {
        let Test { x, yes, no } = self.cond_ask(&u.argument, Some(Ask::Not(u)))?;
        let of = match &x.kind {
            Kind::Truthy(x) => Fact::of(x),
            _ => Fact::of(&x),
        };
        let mut vals = vec![];
        for (was, now) in [(true, false), (false, true)] {
            if self.when(&of, was).ty != Ty::Never {
                vals.push(Value::Bool(now));
            }
        }
        let known = (vals.len() == 1).then(|| Known::of(vals, true));
        let x = Expr::new(Kind::Not(Box::new(x)), Ty::Bool, u.span).with(known);
        Ok(Test {
            x,
            yes: no,
            no: yes,
        })
    }

    pub(crate) fn value_test(&mut self, e: &'s Expression<'s>) -> C<Test> {
        self.operand_test(e, None, Use::Value)
    }

    pub(crate) fn logical_value(
        &mut self,
        l: &'s LogicalExpression<'s>,
        exp: Option<&Ty>,
    ) -> C<Expr> {
        let Test { x, yes, no } = self.logic(l, exp, Use::Value)?;
        self.f().flow = self.join(yes, no);
        Ok(x)
    }

    fn logic(&mut self, l: &'s LogicalExpression<'s>, exp: Option<&Ty>, how: Use) -> C<Test> {
        let and = l.operator == LogicalOperator::And;
        let mut rights = vec![l];
        let mut first = &l.left;
        while let Expression::LogicalExpression(c) = first
            && c.operator == l.operator
        {
            rights.push(c);
            first = &c.left;
        }
        let t = self.operand_test(first, exp, how)?;
        self.clear_operand(&t.x, first, (l, rights.last().copied()), how)?;
        let (mut go, mut out) = if and { (t.yes, t.no) } else { (t.no, t.yes) };
        let mut parts = vec![t.x];
        while let Some(own) = rights.pop() {
            let r = &own.right;
            self.f().flow = go;
            if self.never_runs() {
                go = Flow::dead();
                break;
            }
            let hint = match (exp, &parts[0].ty) {
                (Some(t), _) => Some(t.clone()),
                (None, _) if and => None,
                (None, Ty::Null(t, _)) => Some((**t).clone()),
                (None, t) => Some(t.clone()),
            };
            let hint = hint.as_ref();
            let t = if rights.is_empty() && how == Use::Value {
                self.last_operand(r, hint, exp.is_some())?
            } else {
                self.operand_test(r, exp, how)?
            };
            self.clear_operand(&t.x, r, (l, rights.last().copied()), how)?;
            parts.push(t.x);
            let (next, left) = if and { (t.yes, t.no) } else { (t.no, t.yes) };
            go = next;
            out = self.join(out, left);
        }
        let sure = |p: &Expr| p.known.as_ref().is_none_or(|k| k.sure);
        let ends = self.ends(and, &parts);
        if parts[..ends].iter().all(sure) {
            parts.truncate(ends);
        }
        let x = if parts.len() == 1 {
            parts.remove(0)
        } else if parts.iter().all(|p| p.ty == Ty::Bool) {
            let known = self.logic_values(and, &parts);
            let kind = if and {
                Kind::All(parts)
            } else {
                Kind::Any(parts)
            };
            Expr::new(kind, Ty::Bool, l.span).with(known)
        } else {
            self.short(l, and, parts)?
        };
        let (yes, no) = if and { (go, out) } else { (out, go) };
        Ok(Test { x, yes, no })
    }

    fn clear_operand(
        &self,
        x: &Expr,
        e: &'s Expression<'s>,
        (l, next): (&'s LogicalExpression<'s>, Option<&'s LogicalExpression<'s>>),
        how: Use,
    ) -> C<()> {
        let Some(next) = next.filter(|_| how == Use::Value) else {
            return Ok(());
        };
        let ask = if l.operator == LogicalOperator::And {
            Ask::There(e)
        } else {
            Ask::Or(e, next)
        };
        self.clear_test(x, ask)
    }

    fn operand_test(&mut self, e: &'s Expression<'s>, exp: Option<&Ty>, how: Use) -> C<Test> {
        match unparen(e) {
            _ if how == Use::Test => self.cond(e),
            Expression::LogicalExpression(l) if l.operator != LogicalOperator::Coalesce => {
                self.logic(l, exp, how)
            }
            _ => self.cond_ask(e, None).map(Test::value),
        }
    }

    fn last_operand(&mut self, e: &'s Expression<'s>, hint: Option<&Ty>, exact: bool) -> C<Test> {
        match unparen(e) {
            Expression::LogicalExpression(l) if l.operator != LogicalOperator::Coalesce => {
                return self.logic(l, hint.filter(|_| exact), Use::Value);
            }
            Expression::UnaryExpression(u) if u.operator == UnaryOperator::LogicalNot => {
                return self.not_test(u);
            }
            Expression::BinaryExpression(b) if is_eq(b.operator) => return self.eq_test(b),
            Expression::BinaryExpression(b) if b.operator == BinaryOperator::Instanceof => {
                return self.instance_test(b);
            }
            Expression::BinaryExpression(b) if b.operator == BinaryOperator::In => {
                return self.field_test(b);
            }
            Expression::CallExpression(c) if self.is_list_test(c)? => return self.list_test(c),
            Expression::BooleanLiteral(_) => return self.cond(e),
            _ => {}
        }
        let x = match hint {
            Some(t) if !exact => self.arm(e, t)?,
            _ => self.expr(e, hint)?,
        };
        if self.can_test(&x.ty, e.span()).is_err() || literal(e) {
            let flow = self.fr().flow.clone();
            return Ok(Test {
                x,
                yes: flow.clone(),
                no: flow,
            });
        }
        self.truth(e, x).map(Test::value)
    }

    fn part(&self, and: bool, x: &Expr, on: bool) -> Fact {
        let f = self.when(&Fact::of(x), and == on);
        let empty = match &f.ty {
            _ if and == on || f.known.is_some() => None,
            Ty::Null(t, _) => falsy(t),
            t => falsy(t),
        };
        Fact {
            known: f.known.or(empty),
            ty: f.ty,
        }
    }

    fn ends(&self, and: bool, parts: &[Expr]) -> usize {
        let ends = |p: &Expr| self.part(and, p, true).ty == Ty::Never;
        parts.iter().position(ends).map_or(parts.len(), |i| i + 1)
    }

    fn logic_values(&self, and: bool, parts: &[Expr]) -> Option<Known> {
        let (last, first) = parts[..self.ends(and, parts)].split_last()?;
        let mut all = self.values(&self.own(last))?;
        for p in first {
            let f = self.part(and, p, false);
            all = self.values(&f)?.or(&all);
        }
        Some(all)
    }

    fn short(&mut self, l: &'s LogicalExpression<'s>, and: bool, mut parts: Vec<Expr>) -> C<Expr> {
        let known = self.logic_values(and, &parts);
        let last = parts.pop().expect("a logical expression has two sides");
        let mut ty = match last.kind {
            Kind::Null => Ty::NullLit,
            _ => last.ty.clone().value(),
        };
        let mut kept = vec![];
        for p in parts.iter().rev() {
            let f = self.part(and, p, false);
            ty = match self.one_kind(&f.ty.clone().value(), &ty) {
                Some(t) => t,
                None => return self.no_one_type(l, and, &f.ty, &ty),
            };
            kept.push(f.ty);
        }
        if ty == Ty::NullLit {
            return fail(
                l.span,
                "null-with-a-type",
                "this is always `null`: write a type or a value that can be there",
            );
        }
        let mut held = vec![];
        for value in parts {
            let to = kept.pop().expect("one type for each part");
            let (from, span) = (value.ty.clone(), value.span);
            let at = self.new_local(from.clone());
            let whole = Expr::new(Kind::Local(at), from.clone(), span);
            let narrow = if to == from {
                whole
            } else {
                Expr::new(Kind::Narrow(Box::new(whole), false), to, span)
            };
            held.push(Held {
                value,
                at,
                kept: self.convert(narrow, &ty),
            });
        }
        let last = self.convert(last, &ty);
        let short = Short {
            and,
            parts: held,
            last,
        };
        Ok(Expr::new(Kind::Short(Box::new(short)), ty, l.span).with(known))
    }

    fn no_one_type(
        &self,
        l: &'s LogicalExpression<'s>,
        and: bool,
        left: &Ty,
        right: &Ty,
    ) -> C<Expr> {
        let (a, b) = (self.text(l.left.span()), self.text(l.right.span()));
        let (a_name, b_name) = (self.name(left), self.name(right));
        if and {
            let simple = matches!(
                unparen(&l.left),
                Expression::Identifier(_) | Expression::StaticMemberExpression(_)
            );
            let say = match (left, right) {
                (_, Ty::Bool) if simple => format!("!!{a} && {b}"),
                (_, Ty::Bool) => format!("!!({a}) && {b}"),
                _ => format!("{a} ? {b} : null"),
            };
            let fix = Some((l.span, format!("({say})")));
            return fail_fix(
                l.span,
                "one-type-both-sides",
                format!(
                    "`&&` gives its left side when that is false or empty, so this is {a_name} or {b_name}: write `{say}`"
                ),
                fix,
            );
        }
        fail(
            l.span,
            "one-type-both-sides",
            format!(
                "`||` gives either side, so this is {a_name} or {b_name}: both sides need one type"
            ),
        )
    }
}

fn falsy(t: &Ty) -> Option<Known> {
    let v = match t {
        Ty::Str => Value::Str("".into()),
        Ty::Num(_) => Value::Num(0),
        _ => return None,
    };
    Some(Known::of(vec![v], false))
}
