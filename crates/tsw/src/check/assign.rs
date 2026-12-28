use oxc_ast::ast::{
    AssignmentExpression, AssignmentOperator, AssignmentTarget, BinaryOperator as B,
    ComputedMemberExpression, Expression, IdentifierReference, SimpleAssignmentTarget,
    StaticMemberExpression, TSNonNullExpression, UpdateExpression, UpdateOperator,
};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, FuncId, Kind, Place, Step, Stmt, StmtKind};
use crate::syntax::unparen;
use crate::types::{Num, Ty};
use crate::waits::waits;

use super::accessors::set_call;
use super::assign_when::When;
use super::elsewhere::unknown_name;
use super::flow::{Fact, Path, Root};
use super::keyed::{changing, written_key};
use super::widen::Origin;
use super::{C, Check, Fail, Name, Var, fail, fail_fix};

pub(crate) const RULE: &str = "assignment-in-parentheses";

pub(crate) enum Rhs<'s> {
    One,
    Code(&'s Expression<'s>),
    Made(Expr),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Gives {
    Nothing,
    New,
    Old,
}

pub(crate) struct Change<'s> {
    pub(crate) op: Option<B>,
    pub(crate) rhs: Rhs<'s>,
    pub(crate) gives: Gives,
    pub(crate) sure: bool,
}

impl<'s> Change<'s> {
    pub(crate) fn made(x: Expr) -> Change<'s> {
        Change {
            op: None,
            rhs: Rhs::Made(x),
            gives: Gives::Nothing,
            sure: false,
        }
    }
}

struct Next {
    now: Option<Expr>,
    may_be_null: bool,
    old: Option<Expr>,
}

pub(crate) type Given = C<Option<Expr>>;

pub(crate) enum To<'s> {
    Place(Place),
    Setter {
        on: Expr,
        func: FuncId,
        name: &'s str,
    },
}

pub(crate) struct Spot<'s> {
    pub(crate) place: To<'s>,
    pub(crate) to: Fact,
    pub(crate) from: Option<Origin<'s>>,
    pub(crate) path: Option<Path<'s>>,
    pub(crate) of_this: Option<&'s str>,
    pub(crate) element: bool,
    pub(crate) touches: Vec<Path<'s>>,
}

fn operator(op: AssignmentOperator) -> Option<Option<B>> {
    use AssignmentOperator as A;
    Some(match op {
        A::Assign => None,
        A::Addition => Some(B::Addition),
        A::Subtraction => Some(B::Subtraction),
        A::Multiplication => Some(B::Multiplication),
        A::Division => Some(B::Division),
        A::Remainder => Some(B::Remainder),
        A::Exponential => Some(B::Exponential),
        A::BitwiseAnd => Some(B::BitwiseAnd),
        A::BitwiseOR => Some(B::BitwiseOR),
        A::BitwiseXOR => Some(B::BitwiseXOR),
        A::ShiftLeft => Some(B::ShiftLeft),
        A::ShiftRight => Some(B::ShiftRight),
        _ => return None,
    })
}

impl<'s> Check<'s> {
    pub(crate) fn assign_value(&mut self, a: &'s AssignmentExpression<'s>) -> C<Expr> {
        let mut first = vec![];
        let x = self.assign(a, Gives::New, &mut first)?;
        Ok(after(first, x, a.span))
    }

    pub(crate) fn bare_assignment<T>(&self, a: &'s AssignmentExpression<'s>) -> C<T> {
        let new = format!("({})", self.text(a.span));
        fail_fix(
            a.span,
            RULE,
            format!("a change inside a larger expression stands in its own parentheses: `{new}`"),
            Some((a.span, new)),
        )
    }

    pub(crate) fn assigned_test<T>(&self, a: &'s AssignmentExpression<'s>) -> C<T> {
        if a.operator != AssignmentOperator::Assign {
            return self.bare_assignment(a);
        }
        let (to, by) = (self.text(a.left.span()), self.text(a.right.span()));
        let one = match &a.right {
            Expression::BinaryExpression(_)
            | Expression::LogicalExpression(_)
            | Expression::ConditionalExpression(_)
            | Expression::AssignmentExpression(_) => format!("({by})"),
            _ => by.to_owned(),
        };
        fail(
            a.span,
            RULE,
            format!(
                "this sets `{to}`, it does not compare: write `{to} === {one}` to compare, or `({to} = {by})` to set it and test the value"
            ),
        )
    }

    pub(crate) fn update_value(&mut self, u: &'s UpdateExpression<'s>) -> C<Expr> {
        let gives = if u.prefix { Gives::New } else { Gives::Old };
        let mut first = vec![];
        let x = self.update(u, gives, &mut first)?;
        Ok(after(first, x, u.span))
    }

    pub(crate) fn assign(
        &mut self,
        a: &'s AssignmentExpression<'s>,
        gives: Gives,
        out: &mut Vec<Stmt>,
    ) -> Given {
        if let Some(when) = When::of(a.operator) {
            return self.assign_when(a, when, gives, out);
        }
        let Some(op) = operator(a.operator) else {
            return fail(
                a.span,
                "known-operator",
                "`>>>=` is not part of the language: `>>=` on a `u32` or a `u64` fills with zeros",
            );
        };
        let target = match &a.left {
            AssignmentTarget::AssignmentTargetIdentifier(_)
            | AssignmentTarget::StaticMemberExpression(_)
            | AssignmentTarget::ComputedMemberExpression(_)
            | AssignmentTarget::TSNonNullExpression(_) => a.left.to_simple_assignment_target(),
            _ if gives != Gives::Nothing => {
                return fail(
                    a.span,
                    RULE,
                    "a pattern sets its parts and gives no value: write it as a statement of its own",
                );
            }
            _ if op.is_none() => return self.assign_parts(a, out).map(|()| None),
            _ => {
                return fail(a.span, "valid-syntax", "a pattern takes `=` alone");
            }
        };
        if op.is_none() {
            self.note_slot(&a.right, false);
        }
        let rhs = Rhs::Code(&a.right);
        let sure = false;
        let by = Change {
            op,
            rhs,
            gives,
            sure,
        };
        self.change(target, by, a.span, out)
    }

    pub(crate) fn update(
        &mut self,
        u: &'s UpdateExpression<'s>,
        gives: Gives,
        out: &mut Vec<Stmt>,
    ) -> Given {
        let op = if u.operator == UpdateOperator::Increment {
            B::Addition
        } else {
            B::Subtraction
        };
        let by = Change {
            op: Some(op),
            rhs: Rhs::One,
            gives,
            sure: false,
        };
        self.change(&u.argument, by, u.span, out)
    }

    pub(crate) fn change(
        &mut self,
        target: &'s SimpleAssignmentTarget<'s>,
        by: Change<'s>,
        span: Span,
        out: &mut Vec<Stmt>,
    ) -> Given {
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
            SimpleAssignmentTarget::TSNonNullExpression(x) => self.change_there(x, by, span, out),
            other => fail(other.span(), "known-syntax", "cannot assign to this"),
        }
    }

    fn change_there(
        &mut self,
        x: &'s TSNonNullExpression<'s>,
        by: Change<'s>,
        span: Span,
        out: &mut Vec<Stmt>,
    ) -> Given {
        if by.op.is_none() {
            return self.no_need_of_sure(x);
        }
        let by = Change { sure: true, ..by };
        match without_sure(x) {
            Expression::Identifier(id) => self.change_local(id, by, span, out),
            Expression::StaticMemberExpression(m) => self.change_field(m, by, span, out),
            Expression::ComputedMemberExpression(c) => self.change_index(c, by, span, out),
            other => fail(other.span(), "known-syntax", "cannot assign to this"),
        }
    }

    pub(crate) fn no_need_of_sure<T>(&self, x: &TSNonNullExpression<'_>) -> C<T> {
        let place = self.text(without_sure(x).span());
        fail_fix(
            x.span,
            "never-null",
            format!("a place that is set needs no `!`: write `{place}`"),
            Some((x.span, place.to_owned())),
        )
    }

    pub(crate) fn changeable(&mut self, id: &'s IdentifierReference<'s>) -> C<Var> {
        let n = id.name.as_str();
        match self.named(id)? {
            Some(Name::Bad) => Err(Fail::Told),
            Some(Name::Var(v)) if v.mutable => Ok(v),
            None if !self.const_names.contains_key(n) => unknown_name(n, id.span),
            _ => fail(
                id.span,
                "only-let-changes",
                format!("`{n}` keeps the value it starts with: change a `let` instead"),
            ),
        }
    }

    pub(crate) fn set_local(&mut self, v: &Var, x: Expr, span: Span, out: &mut Vec<Stmt>) -> C<()> {
        let root = v.id;
        if let Some(k) = &v.known
            && !self.values(&self.own(&x)).is_some_and(|x| x.within(k))
        {
            return fail(
                x.span,
                "known-literal",
                format!(
                    "this variable holds only {}, because it starts from a value known to be that: write its type where it is declared, `let x: {} = ...`",
                    k.shown(" or "),
                    self.name(self.local_ty(root))
                ),
            );
        }
        if let Some(at) = v.read
            && matches!(self.own(&x).ty, Ty::Null(..) | Ty::NullLit)
            && !self.is_an_element(&x)
        {
            let ty = self.name(self.local_ty(root));
            return fail_fix(
                x.span,
                "null-with-a-type",
                format!(
                    "this variable starts from an element, so TypeScript takes it as never `null`: write its type where it is declared, `let x: {ty} = ...`"
                ),
                Some((Span::new(at, at), format!(": {ty}"))),
            );
        }
        let own = self.assigned(self.local_ty(root), &x);
        out.push(Stmt {
            kind: StmtKind::Set(Place::Local(root), x),
            span,
        });
        let fr = self.f();
        fr.sets.push(root);
        fr.flow.forget_root(root);
        if v.unset.is_some() {
            fr.flow.fill(root);
        }
        let path = Path {
            root: Root::Local(root),
            names: vec![],
        };
        if let Some(f) = own {
            self.f().flow.learn(&path, f);
        }
        self.changed(Root::Local(root));
        Ok(())
    }

    pub(crate) fn change_local(
        &mut self,
        id: &'s IdentifierReference<'s>,
        by: Change<'s>,
        span: Span,
        out: &mut Vec<Stmt>,
    ) -> Given {
        let v = self.changeable(id)?;
        let gives = by.gives;
        let made = self.next_value((&v, id), by, span, out);
        if made.is_err() {
            self.f().flow.fill(v.id);
        }
        let Next {
            now,
            old,
            may_be_null,
        } = made?;
        match now {
            Some(x) => self.set_local(&v, x, span, out)?,
            None if gives == Gives::New => return Ok(Some(self.assumed(&Ty::F64, span))),
            None => {}
        }
        let given = match gives {
            Gives::Nothing => None,
            Gives::New => Some(self.var_value(&v, span)),
            Gives::Old => old,
        };
        if may_be_null {
            self.f().flow.forget_root(v.id);
        }
        Ok(given)
    }

    fn next_value(
        &mut self,
        (v, id): (&Var, &'s IdentifierReference<'s>),
        by: Change<'s>,
        span: Span,
        out: &mut Vec<Stmt>,
    ) -> C<Next> {
        let Change { op, rhs, gives, .. } = by;
        let declared = self.local_ty(v.id).clone();
        let from = self.origin_of(self.symbol(id));
        let (mut old, mut may_be_null) = (None, false);
        let x = match op {
            None => match rhs {
                Rhs::Code(r) => {
                    let held = Fact::new(declared.clone(), v.known.clone());
                    match self.formed_as(r, &held) {
                        Some(x) => x,
                        None => self.put_code(from, r, &Fact::bare(declared))?,
                    }
                }
                Rhs::Made(x) => {
                    let at = x.span;
                    self.put(from, x, &declared, at)?
                }
                Rhs::One => unreachable!("`++` has an operator"),
            },
            Some(op) => {
                self.has_value(v, id)?;
                let mut now = self.var_value(v, id.span);
                if by.sure {
                    may_be_null = now.ty.nil().is_some();
                    now = self.asserted(now, span)?;
                } else if let Ty::Null(..) = now.ty {
                    self.assumed_there.extend(v.read.map(|_| id.span));
                    return self.null_operand(&now.ty, id.span);
                }
                let loose = now.loose;
                if gives == Gives::Old {
                    let [first, again] = self.kept(now, out);
                    now = first;
                    old = Some(again);
                }
                let ty = now.ty.clone();
                let Some(right) = self.operand((op, &ty), rhs, from, loose, span)? else {
                    return Ok(Next {
                        now: None,
                        old,
                        may_be_null,
                    });
                };
                let x = self.stepped(now, op, right, span)?;
                self.fit(x, &declared, span)?
            }
        };
        Ok(Next {
            now: Some(x),
            old,
            may_be_null,
        })
    }

    fn stepped(&mut self, now: Expr, op: B, right: Expr, span: Span) -> C<Expr> {
        let ty = now.ty.clone();
        let kind = if op == B::Exponential {
            return self.real_of("pow", vec![now, right], &ty, span);
        } else if ty == Ty::Str {
            Kind::Join(vec![now, right])
        } else {
            Kind::Chain(Box::new(now), vec![Step { op, right, span }])
        };
        Ok(Expr::new(kind, ty, span))
    }

    pub(crate) fn put(
        &mut self,
        from: Option<Origin<'s>>,
        x: Expr,
        want: &Ty,
        at: Span,
    ) -> C<Expr> {
        let ty = x.ty.clone();
        let done = self.fit(x, want, at);
        match from {
            Some(from) if done.is_err() && self.widen(&from, want, &ty) => {
                Ok(self.assumed(want, at))
            }
            _ => done,
        }
    }

    pub(crate) fn put_code(
        &mut self,
        from: Option<Origin<'s>>,
        e: &'s Expression<'s>,
        want: &Fact,
    ) -> C<Expr> {
        let done = self.elem_as(e, want);
        let (Err(_), Some(from)) = (&done, from) else {
            return done;
        };
        let own = self.tried(|s| s.expr(e, None).map(|x| x.ty));
        if own.is_some_and(|own| self.widen(&from, &want.ty, &own)) {
            return Ok(self.assumed(&want.ty, e.span()));
        }
        done
    }

    fn operand(
        &mut self,
        (op, t): (B, &Ty),
        rhs: Rhs<'s>,
        from: Option<Origin<'s>>,
        loose: bool,
        span: Span,
    ) -> C<Option<Expr>> {
        let x = match rhs {
            Rhs::Code(r) if t.num().is_some() => {
                let hint = if matches!(op, B::Division | B::Exponential) && t.int().is_some() {
                    &Ty::F64
                } else {
                    t
                };
                let loose = loose && super::chain::on_bits(op);
                let x = self.expr(r, (!loose).then_some(hint))?;
                self.asked_for(&x.ty, r)?;
                if (x.ty == Ty::F64 || matches!(op, B::Division | B::Exponential))
                    && t.int().is_some()
                {
                    return self.becomes_number((op, t), &x, from, span);
                }
                if loose && *t == Ty::I64 && self.loose(r, &x) {
                    return self.loose_bits(op.as_str(), r, from);
                }
                self.fit(x, t, r.span())?
            }
            Rhs::Code(r) if op == B::Addition && *t == Ty::Str => {
                let x = self.expr(r, Some(t))?;
                self.mixed_add(t, &x.ty, span)?;
                self.fit(x, t, r.span())?
            }
            Rhs::Code(r) => self.expr_as(r, t)?,
            Rhs::Made(_) => unreachable!("a pattern assigns without an operator"),
            Rhs::One => match t {
                Ty::Num(n) if n.is_float() => Expr::new(Kind::Float(1.0), t.clone(), span),
                Ty::Num(_) => Expr::new(Kind::Int(1), t.clone(), span),
                Ty::Mix(..) => return self.many_parts(t, None, span),
                Ty::Null(..) => return self.null_operand(t, span),
                _ => return fail(span, "known-operator", "++/-- needs a number"),
            },
        };
        self.note_num(span, t);
        self.arith_ok(op, t, span)?;
        Ok(Some(x))
    }

    fn becomes_number(
        &mut self,
        (op, t): (B, &Ty),
        x: &Expr,
        from: Option<Origin<'s>>,
        span: Span,
    ) -> C<Option<Expr>> {
        if x.num().is_some() && from.is_some_and(|from| self.widen(&from, t, &Ty::F64)) {
            return Ok(None);
        }
        let name = self.name(t);
        if op == B::Division {
            return fail(
                span,
                "int-division",
                format!(
                    "`/` gives a number, and this holds {name}: `idiv(a, b)` divides whole numbers and drops the rest"
                ),
            );
        }
        if op == B::Exponential {
            let to = t.num().unwrap_or(Num::I64).conv();
            return fail(
                span,
                "no-mixed-numbers",
                format!(
                    "`**` gives a number, and this holds {name}: `x = {to}(x ** y)` drops the part after the point, or make this a `number` where it is declared"
                ),
            );
        }
        fail(
            x.span,
            "no-mixed-numbers",
            format!(
                "this holds {name}, and `{}` with {} gives a number: convert the value with `{}(...)`, or make this a `number` where it is declared",
                op.as_str(),
                self.name(&x.ty),
                t.num().unwrap_or(Num::I64).conv()
            ),
        )
    }

    fn change_place(
        &mut self,
        (place, from): (To<'s>, Option<Origin<'s>>),
        to: &Fact,
        by: Change<'s>,
        span: Span,
        out: &mut Vec<Stmt>,
    ) -> C<(Option<Fact>, Option<Expr>)> {
        let t = &to.ty;
        let mut given = None;
        let (kind, own) = match by.op {
            None => {
                let x = match by.rhs {
                    Rhs::Code(r) => self.put_code(from, r, to)?,
                    Rhs::Made(x) => {
                        let at = x.span;
                        let x = self.put(from, x, t, at)?;
                        self.within(x, to)?
                    }
                    Rhs::One => unreachable!("`++` has an operator"),
                };
                let own = self.assigned(t, &x);
                let x = if by.gives == Gives::New {
                    let [x, again] = self.kept(x, out);
                    given = Some(match &own {
                        Some(f) => self.seen_as(again, f, false),
                        None => again,
                    });
                    x
                } else {
                    x
                };
                let set = match place {
                    To::Place(Place::Index(on, key)) if self.t.record(&on.ty).is_some() => {
                        self.record_set((on, key), x)?
                    }
                    To::Place(place) => StmtKind::Set(place, x),
                    To::Setter { on, func, .. } => set_call(on, func, x, span),
                };
                (set, own)
            }
            Some(op) => {
                if let Some(k) = &to.known {
                    return self.outside(k, t, span);
                }
                if let (_, Some(_)) = t.clone().opened() {
                    self.lits_mismatch(&Ty::I64, None, t, span)?;
                    return Ok((None, None));
                }
                let loose = from.as_ref().is_some_and(|from| self.loose_origin(from));
                let Some(x) = self.operand((op, t), by.rhs, from, loose, span)? else {
                    return Ok((None, None));
                };
                keeps_changes(&x)?;
                let To::Place(place) = place else {
                    unreachable!("a setter is given a whole value")
                };
                (StmtKind::Bump(place, op, x), None)
            }
        };
        out.push(Stmt { kind, span });
        Ok((own, given))
    }

    fn change_field(
        &mut self,
        m: &'s StaticMemberExpression<'s>,
        by: Change<'s>,
        span: Span,
        out: &mut Vec<Stmt>,
    ) -> Given {
        let spot = self.field_spot(m, by.op.is_some())?;
        self.change_spot(spot, by, span, out)
    }

    fn change_index(
        &mut self,
        c: &'s ComputedMemberExpression<'s>,
        by: Change<'s>,
        span: Span,
        out: &mut Vec<Stmt>,
    ) -> Given {
        let spot = self.index_spot(c, by.op.is_some())?;
        self.change_spot(spot, by, span, out)
    }

    fn read_first(&self, spot: &Spot<'s>, by: &Change<'s>, span: Span) -> C<bool> {
        let Some(op) = by.op else {
            return Ok(false);
        };
        let there = spot.path.as_ref().and_then(|p| self.fr().flow.get(p));
        let there = there.is_some_and(|f| f.ty.nil().is_none());
        let entry = self.is_entry(&spot.place);
        if entry && !there && !by.sure {
            let what = match by.rhs {
                Rhs::Code(e) => self.text(e.span()),
                _ => "1",
            };
            return self.no_bump(spot, (op.as_str(), what), by.gives, span);
        }
        Ok(op == B::Exponential
            || by.sure
            || by.gives != Gives::Nothing
            || matches!(spot.place, To::Setter { .. })
            || there && (entry || spot.to.ty.nil().is_some()))
    }

    pub(crate) fn change_spot(
        &mut self,
        spot: Spot<'s>,
        by: Change<'s>,
        span: Span,
        out: &mut Vec<Stmt>,
    ) -> Given {
        let gives = by.gives;
        let mut old = None;
        let mut may_be_null = false;
        let (spot, by) = match by.op {
            Some(op) if self.read_first(&spot, &by, span)? => {
                let (spot, now) = self.kept_spot(spot, span, out)?;
                may_be_null = by.sure && now.ty.nil().is_some() && spot.to.ty.nil().is_some();
                let mut now = match &now.ty {
                    _ if by.sure => self.asserted(now, span)?,
                    Ty::Null(t, _) if spot.to.ty.nil().is_none() => {
                        let ty = (**t).clone();
                        Expr::new(Kind::NotNull(Box::new(now)), ty, span)
                    }
                    _ => now,
                };
                let loose = now.loose;
                if gives == Gives::Old {
                    let [first, again] = self.kept(now, out);
                    now = first;
                    old = Some(again);
                }
                let ty = now.ty.clone();
                let from = spot.from.clone();
                let Some(right) = self.operand((op, &ty), by.rhs, from, loose, span)? else {
                    let none = self.assumed(&Ty::F64, span);
                    return Ok((gives != Gives::Nothing).then_some(none));
                };
                keeps_changes(&right)?;
                let rhs = Rhs::Made(self.stepped(now, op, right, span)?);
                let op = None;
                (spot, Change { op, rhs, ..by })
            }
            None if gives == Gives::New => (self.held_spot(spot, out), by),
            _ => (spot, by),
        };
        let place = (spot.place, spot.from);
        let (own, given) = self.change_place(place, &spot.to, by, span, out)?;
        let flow = &mut self.f().flow;
        if let Some(name) = spot.of_this {
            flow.set_field(name);
        }
        if let Some(p) = spot.path {
            flow.forget(&p);
            if !may_be_null && let Some(f) = own.or(spot.element.then_some(spot.to)) {
                flow.learn(&p, f);
            }
            self.changed(p.root);
        }
        for p in &spot.touches {
            self.f().flow.forget(p);
            self.changed(p.root);
        }
        Ok(given.or(old))
    }

    pub(crate) fn field_spot(
        &mut self,
        m: &'s StaticMemberExpression<'s>,
        read: bool,
    ) -> C<Spot<'s>> {
        let mut spot = self.named_spot((&m.object, &m.property.name), m.span, read)?;
        spot.path = self.path_of_member(m)?;
        Ok(spot)
    }

    fn named_spot(
        &mut self,
        (object, name): (&'s Expression<'s>, &'s str),
        span: Span,
        read: bool,
    ) -> C<Spot<'s>> {
        self.change_ok(object)?;
        let on_this = match unparen(object) {
            Expression::ThisExpression(t) => Some(t.span),
            _ => None,
        };
        let mut on = match on_this {
            Some(at) => self.this_value(at)?,
            None => self.expr(object, None)?,
        };
        self.writable(object, &on.ty)?;
        if let Some(own) = self.record_here(&on.ty, span) {
            let key = self.record_name(&on.ty, &own, name, span)?;
            let from = Origin::of(object).field(name);
            return Ok(self.record_spot(&own, (on, key), from, None));
        }
        on.ty = changing(self.t.bound(&on.ty));
        self.has_name(&on.ty, name, span)?;
        if read && on_this.is_some() && self.fr().flow.is_unset(name) {
            return fail(
                span,
                "field-set-before-read",
                format!(
                    "`this.{name}` is read before the constructor sets it: assign `this.{name} = ...` first, or give the field a value where it is declared"
                ),
            );
        }
        if self.has_accessor(&on.ty, name) {
            if let Some(at) = on_this {
                self.this_ready(at)?;
            }
            return self.setter_spot(on, name, span);
        }
        let (i, to) = self.field_to_set(object, &on.ty, name, span, on_this.is_some())?;
        let value = self.value_of_field(&on.ty, name);
        Ok(Spot {
            place: To::Place(Place::Field(on, i)),
            to,
            from: Some(match value {
                Some(v) => Origin::of(v),
                None => Origin::of(object).field(name),
            }),
            path: None,
            of_this: on_this.map(|_| name),
            element: false,
            touches: vec![],
        })
    }

    pub(crate) fn field_to_set(
        &mut self,
        object: &'s Expression<'s>,
        on: &Ty,
        name: &str,
        span: Span,
        on_this: bool,
    ) -> C<(usize, Fact)> {
        self.field_writable(object.span(), on, name, span)?;
        self.class_field_writable(on, name, span, on_this)?;
        let (i, ty) = self.field(on, name, span)?;
        self.one_field(on, name, &ty, span)?;
        let known = self.known_field(on, name);
        Ok((i, Fact { ty, known }))
    }

    pub(crate) fn index_spot(
        &mut self,
        c: &'s ComputedMemberExpression<'s>,
        read: bool,
    ) -> C<Spot<'s>> {
        if let Some(name) = written_key(&c.expression) {
            let mut spot = self.named_spot((&c.object, name), c.span, read)?;
            spot.path = self.path_of_index(c)?;
            return Ok(spot);
        }
        self.change_ok(&c.object)?;
        let on = self.expr(&c.object, None)?;
        if let Some(ty) = self.rigid_at(&on.ty, &c.expression, c.span)? {
            self.writable(&c.object, &self.t.bound(&on.ty))?;
            let at = Expr::new(Kind::Null, Ty::I64, c.span);
            return Ok(Spot {
                to: Fact::bare(ty),
                place: To::Place(Place::Index(on, at)),
                from: None,
                path: None,
                of_this: None,
                element: false,
                touches: vec![],
            });
        }
        let on = self.match_texts(on);
        self.writable(&c.object, &on.ty)?;
        if self.t.tuple(&on.ty).is_some() {
            return self.tuple_spot(on, c);
        }
        if let Some(own) = self.record_here(&on.ty, c.span) {
            let key = self.record_key(&own, &c.expression)?;
            let path = self.path_of_index(c)?;
            let from = Origin::of(&c.object).element();
            return Ok(self.record_spot(&own, (on, key), from, path));
        }
        if let Ty::Mix(..) = on.ty.there() {
            return self.one_part_first(&on.ty, c.object.span());
        }
        if self.has_keys(&on.ty) {
            return self.keyed_spot(on, c);
        }
        if let Ty::Null(..) = on.ty {
            return self.maybe_null(&on.ty, c.object.span());
        }
        let to = self.indexed(&on.ty, c.span)?;
        let at = self.list_place(&c.expression)?;
        Ok(Spot {
            place: To::Place(Place::Index(on, at)),
            to,
            from: Some(Origin::of(&c.object).element()),
            path: self.path_of_index(c)?,
            of_this: None,
            element: true,
            touches: vec![],
        })
    }

    fn one_field(&self, on: &Ty, name: &str, ty: &Ty, span: Span) -> C<()> {
        for st in self.t.members(on) {
            let p = self.t.field_named(st, name);
            let own = p.is_some_and(|p| self.t.same(&self.t.field(st, p).1, ty));
            if !own {
                return self.not_in_all(on, name, span);
            }
        }
        Ok(())
    }

    fn class_field_writable(&self, ot: &Ty, name: &str, span: Span, on_this: bool) -> C<()> {
        let Some(ci) = self.t.class_of(ot) else {
            return Ok(());
        };
        let class = &self.t.classes[ci];
        let fields = &self.t.structs[class.st].fields;
        let Some(p) = fields.iter().position(|(n, _)| n == name) else {
            return Ok(());
        };
        let fr = self.fr();
        if class.readonly[p] && !(fr.ctor && on_this && fr.class == Some(class.owner[p])) {
            return fail(
                span,
                "readonly-set-once",
                format!("`{name}` is readonly: it is set only in the constructor"),
            );
        }
        self.private_ok(ot, name, span)
    }
}

fn without_sure<'s>(x: &'s TSNonNullExpression<'s>) -> &'s Expression<'s> {
    let mut e = unparen(&x.expression);
    while let Expression::TSNonNullExpression(x) = e {
        e = unparen(&x.expression);
    }
    e
}

pub(crate) fn after(first: Vec<Stmt>, x: Option<Expr>, span: Span) -> Expr {
    let x = x.expect("the caller asks for the value");
    let (ty, known, loose) = (x.ty.clone(), x.known.clone(), x.loose);
    let made = Expr::new(Kind::After(first, Box::new(x)), ty, span).with(known);
    Expr { loose, ..made }
}

fn keeps_changes(x: &Expr) -> C<()> {
    if !waits(x) {
        return Ok(());
    }
    fail(
        x.span,
        "wait-before-change",
        "the place on the left is read before the wait, so a change made to it while this waits is lost: wait first, `const v = await f(...);`, then change it with `v`",
    )
}
