use oxc_ast::ast::{
    AssignmentExpression, AssignmentOperator, AssignmentTarget, BinaryOperator as B,
    ComputedMemberExpression, Expression, IdentifierReference, SimpleAssignmentTarget,
    StaticMemberExpression, UpdateExpression, UpdateOperator,
};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind, Place, Step, Stmt, StmtKind};
use crate::syntax::unparen;
use crate::types::{Ro, Ty};

use super::flow::Path;
use super::{C, Check, Fail, Name, fail};

type Change<'s> = (Option<B>, Option<&'s Expression<'s>>);

fn operator(op: AssignmentOperator) -> Option<Option<B>> {
    use AssignmentOperator as A;
    Some(match op {
        A::Assign => None,
        A::Addition => Some(B::Addition),
        A::Subtraction => Some(B::Subtraction),
        A::Multiplication => Some(B::Multiplication),
        A::Division => Some(B::Division),
        A::Remainder => Some(B::Remainder),
        A::BitwiseAnd => Some(B::BitwiseAnd),
        A::BitwiseOR => Some(B::BitwiseOR),
        A::BitwiseXOR => Some(B::BitwiseXOR),
        A::ShiftLeft => Some(B::ShiftLeft),
        A::ShiftRight => Some(B::ShiftRight),
        _ => return None,
    })
}

impl<'s> Check<'s> {
    pub(crate) fn assign(&mut self, a: &'s AssignmentExpression<'s>, out: &mut Vec<Stmt>) -> C<()> {
        let Some(op) = operator(a.operator) else {
            return fail(
                a.span,
                "known-operator",
                "this assignment operator is not supported",
            );
        };
        let target = match &a.left {
            AssignmentTarget::AssignmentTargetIdentifier(_)
            | AssignmentTarget::StaticMemberExpression(_)
            | AssignmentTarget::ComputedMemberExpression(_) => a.left.to_simple_assignment_target(),
            _ => {
                return fail(
                    a.span,
                    "destructure-names",
                    "destructuring assignment is not supported",
                );
            }
        };
        if let Expression::AwaitExpression(w) = &a.right {
            let SimpleAssignmentTarget::AssignmentTargetIdentifier(id) = target else {
                return into_locals(w.span);
            };
            if op.is_some() {
                return into_locals(w.span);
            }
            let (root, declared) = self.changeable(id)?;
            let got = self.await_into(w, out)?;
            let x = self.fit(got, &declared, w.span)?;
            self.set_local(root, x, a.span, out);
            return Ok(());
        }
        if op.is_none()
            && matches!(
                target,
                SimpleAssignmentTarget::AssignmentTargetIdentifier(_)
            )
        {
            self.note_slot(&a.right, false);
        }
        self.change(target, (op, Some(&a.right)), a.span, out)
    }

    pub(crate) fn update(&mut self, u: &'s UpdateExpression<'s>, out: &mut Vec<Stmt>) -> C<()> {
        let op = if u.operator == UpdateOperator::Increment {
            B::Addition
        } else {
            B::Subtraction
        };
        self.change(&u.argument, (Some(op), None), u.span, out)
    }

    fn change(
        &mut self,
        target: &'s SimpleAssignmentTarget<'s>,
        by: Change<'s>,
        span: Span,
        out: &mut Vec<Stmt>,
    ) -> C<()> {
        match target {
            SimpleAssignmentTarget::AssignmentTargetIdentifier(id) => {
                self.change_local(id, by, span, out)
            }
            SimpleAssignmentTarget::StaticMemberExpression(m) => {
                self.change_field(m, by, span, out)
            }
            SimpleAssignmentTarget::ComputedMemberExpression(c) => {
                self.change_index(c, by, span, out)
            }
            other => fail(other.span(), "known-syntax", "cannot assign to this"),
        }
    }

    fn changeable(&mut self, id: &'s IdentifierReference<'s>) -> C<(usize, Ty)> {
        let n = id.name.as_str();
        match self.lookup(id)? {
            Some(Name::Bad) => Err(Fail::Told),
            Some(Name::Var(v)) if v.mutable => Ok((v.id, self.local_ty(v.id).clone())),
            None if !self.const_names.contains_key(n) => {
                fail(id.span, "known-name", format!("unknown `{n}`"))
            }
            _ => fail(
                id.span,
                "only-let-changes",
                format!("`{n}` is const or a parameter"),
            ),
        }
    }

    fn set_local(&mut self, root: usize, x: Expr, span: Span, out: &mut Vec<Stmt>) {
        let own = match &x.kind {
            Kind::Fit(inner) => inner.ty.clone(),
            _ => x.ty.clone(),
        };
        let declared = self.local_ty(root).clone();
        out.push(Stmt {
            kind: StmtKind::Set(Place::Local(root), x),
            span,
        });
        let fr = self.f();
        fr.sets.push(root);
        fr.flow.forget_root(root);
        let path = Path {
            root,
            names: vec![],
        };
        self.learn_value(&path, &declared, &own);
    }

    fn change_local(
        &mut self,
        id: &'s IdentifierReference<'s>,
        (op, rhs): Change<'s>,
        span: Span,
        out: &mut Vec<Stmt>,
    ) -> C<()> {
        let (root, declared) = self.changeable(id)?;
        let x = match (op, rhs) {
            (None, Some(r)) => self.expr_as(r, &declared)?,
            (Some(op), rhs) => {
                let Some(Name::Var(v)) = self.lookup(id)? else {
                    unreachable!("a variable that changes was found above")
                };
                let now = self.var_value(&v, id.span);
                let ty = now.ty.clone();
                let right = self.operand(op, &ty, rhs, span)?;
                let kind = if ty == Ty::Str {
                    Kind::Join(vec![now, right])
                } else {
                    Kind::Chain(Box::new(now), vec![Step { op, right, span }])
                };
                self.convert(Expr::new(kind, ty, span), &declared)
            }
            (None, None) => unreachable!("an assignment has a value"),
        };
        self.set_local(root, x, span, out);
        Ok(())
    }

    fn operand(&mut self, op: B, t: &Ty, rhs: Option<&'s Expression<'s>>, span: Span) -> C<Expr> {
        let x = match rhs {
            Some(r) if op == B::Addition && *t == Ty::Str => {
                let x = self.expr(r, Some(t))?;
                self.mixed_add(t, &x.ty, span)?;
                self.fit(x, t, r.span())?
            }
            Some(r) => self.expr_as(r, t)?,
            None => match t {
                Ty::Num(n) if n.is_float() => Expr::new(Kind::Float(1.0), t.clone(), span),
                Ty::Num(_) => Expr::new(Kind::Int(1), t.clone(), span),
                _ => return fail(span, "known-operator", "++/-- needs a number"),
            },
        };
        self.note_num(span, t);
        self.arith_ok(op, t, span)?;
        Ok(x)
    }

    fn change_place(
        &mut self,
        place: Place,
        t: &Ty,
        (op, rhs): Change<'s>,
        span: Span,
        out: &mut Vec<Stmt>,
    ) -> C<Ty> {
        let (kind, own) = match op {
            None => {
                let x = self.expr_as(rhs.expect("an assignment has a value"), t)?;
                let own = match &x.kind {
                    Kind::Fit(inner) => inner.ty.clone(),
                    _ => x.ty.clone(),
                };
                (StmtKind::Set(place, x), own)
            }
            Some(op) => {
                let x = self.operand(op, t, rhs, span)?;
                (StmtKind::Bump(place, op, x), t.clone())
            }
        };
        out.push(Stmt { kind, span });
        Ok(own)
    }

    fn change_field(
        &mut self,
        m: &'s StaticMemberExpression<'s>,
        by: Change<'s>,
        span: Span,
        out: &mut Vec<Stmt>,
    ) -> C<()> {
        self.change_ok(&m.object)?;
        let name = m.property.name.as_str();
        let on_this = match unparen(&m.object) {
            Expression::ThisExpression(t) => Some(t.span),
            _ => None,
        };
        let mut on = match on_this {
            Some(at) => self.this_value(at)?,
            None => {
                let on = self.expr(&m.object, None)?;
                self.writable(&m.object, &on.ty)?;
                on
            }
        };
        on.ty = match on.ty {
            Ty::Struct(i, _) => Ty::Struct(i, Ro::Mut),
            Ty::Variant(u, v, _) => Ty::Variant(u, v, Ro::Mut),
            t => t,
        };
        if by.0.is_some() && on_this.is_some() && self.fr().flow.is_unset(name) {
            return fail(
                m.span,
                "field-set-before-read",
                format!(
                    "`this.{name}` is read before the constructor sets it: assign `this.{name} = ...` first, or give the field a value where it is declared"
                ),
            );
        }
        self.field_writable(m.object.span(), &on.ty, name, m.span)?;
        self.class_field_writable(&on.ty, name, m, on_this.is_some())?;
        let (i, ft) = self.field(&on.ty, name, m.span)?;
        let own = self.change_place(Place::Field(on, i), &ft, by, span, out)?;
        if on_this.is_some() {
            self.f().flow.set_field(name);
        }
        if let Some(mut p) = self.path_of(&m.object)? {
            p.names.push(name);
            self.f().flow.forget(&p);
            self.learn_value(&p, &ft, &own);
        }
        Ok(())
    }

    fn class_field_writable(
        &self,
        ot: &Ty,
        name: &str,
        m: &'s StaticMemberExpression<'s>,
        on_this: bool,
    ) -> C<()> {
        let Some(ci) = self.t.class_of(ot) else {
            return Ok(());
        };
        let class = &self.t.classes[ci];
        let fields = &self.t.structs[class.st].fields;
        let Some(p) = fields.iter().position(|(n, _)| n == name) else {
            return Ok(());
        };
        let fr = self.fr();
        if class.readonly[p] && !(fr.ctor && on_this && fr.class == Some(ci)) {
            return fail(
                m.span,
                "readonly-set-once",
                format!("`{name}` is readonly: it is set only in the constructor"),
            );
        }
        self.private_ok(ot, name, m.span)
    }

    fn change_index(
        &mut self,
        c: &'s ComputedMemberExpression<'s>,
        by: Change<'s>,
        span: Span,
        out: &mut Vec<Stmt>,
    ) -> C<()> {
        self.change_ok(&c.object)?;
        let on = self.expr(&c.object, None)?;
        self.writable(&c.object, &on.ty)?;
        let el = self.indexed(&on.ty, c.span)?;
        let at = self.expr_as(&c.expression, &Ty::I64)?;
        self.change_place(Place::Index(on, at), &el, by, span, out)?;
        Ok(())
    }
}

fn into_locals(span: Span) -> C<()> {
    fail(
        span,
        "await-into-locals",
        "await can only be assigned to a plain variable: `x = await f(...)`",
    )
}
